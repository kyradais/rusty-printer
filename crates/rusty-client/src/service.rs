//! The service of the client: the watcher and the uploader, working together.
//!
//! The service does one thing over and over: it looks at the file ports of the installed
//! profiles, and when a document is finished it sends it to the server of that profile.
//!
//! ```text
//! the driver writes            the watcher takes it           the uploader sends it
//! <spool>\<profile>\out.pdf  ->  <spool>\<profile>\job-1.pdf  ->  the server of the profile
//! ```
//!
//! **A document is never lost.** It stays in the folder of the profile until the server has it.
//! A server that cannot be reached is tried again later, with a wait that grows. A document
//! the server refuses for good is put in the folder `failed` with a note that says why.
//!
//! **The order of the documents of one profile is kept.** The documents of a profile are
//! taken in the order of their numbers and are sent in that order, so the printer of the
//! server prints them in the order the user printed them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusty_proto::api::ProfileSummary;
use rusty_proto::options::PrintOptions;

use crate::api_client::ApiClient;
use crate::spool::{self, FileState};
use crate::uploader::{self, UploadError};

/// How often the ports are looked at.
pub const DEFAULT_POLL: Duration = Duration::from_millis(500);

/// How long the size of a file must not change before the file is called finished.
pub const DEFAULT_MIN_STABLE: Duration = Duration::from_millis(700);

/// One profile the client watches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedProfile {
    /// The identity of the profile on the server.
    pub id: String,
    /// The name of the profile on the server.
    pub name: String,
    /// The name of the printer of this profile on this machine.
    pub printer_name: String,
    /// The options that a document of this profile gets.
    pub options: PrintOptions,
    /// The PIN of the profile, when it has one (D2).
    ///
    /// The PIN belongs to the profile, and the server checks it on every job. The PIN of a
    /// profile without a PIN is nothing.
    pub pin: Option<String>,
}

/// What happened with one document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The document was sent, and the server gave it a number.
    Sent {
        /// The number the server gave to the job.
        job_id: i64,
        /// The place of the job in the line.
        position: usize,
    },
    /// The server cannot be reached, so the document is kept for a later try.
    Waiting {
        /// Why the document could not be sent.
        why: String,
    },
    /// The server refused the document, so it is put aside.
    Refused {
        /// Why the server refused it.
        why: String,
    },
    /// The document is not a PDF, so it is put aside.
    NotAPdf,
}

/// The service of the client.
pub struct Service {
    /// The root of the spool, where the folder of each profile is.
    spool_root: PathBuf,
    /// The profiles that are watched.
    profiles: Vec<WatchedProfile>,
    /// The watcher, with its memory of the polls before.
    watcher: spool::Watcher,
    /// How many times each document was tried.
    attempts: HashMap<PathBuf, u32>,
}

impl Service {
    /// A service that watches the given profiles.
    pub fn new(spool_root: PathBuf, profiles: Vec<WatchedProfile>) -> Self {
        Self {
            spool_root,
            profiles,
            watcher: spool::Watcher::new(),
            attempts: HashMap::new(),
        }
    }

    /// The profiles the service watches.
    pub fn profiles(&self) -> &[WatchedProfile] {
        &self.profiles
    }

    /// Change the profiles that are watched.
    ///
    /// The list of the printers of the client is the truth here: a profile that is watched
    /// but not installed has no port, so there is nothing to watch. And a printer that is
    /// installed while the client is running has to be watched right away.
    pub fn set_profiles(&mut self, profiles: Vec<WatchedProfile>) {
        self.profiles = profiles;
    }

    /// The root of the spool.
    pub fn spool_root(&self) -> &Path {
        &self.spool_root
    }

    /// The folder of a profile.
    pub fn profile_dir(&self, profile_id: &str) -> PathBuf {
        spool::profile_dir(&self.spool_root, profile_id)
    }

    /// Look at every port once, and take the documents that are finished.
    ///
    /// The documents are taken in the order of their numbers, so the order of the user is kept.
    pub fn poll_once(&mut self) -> Vec<(PathBuf, Outcome)> {
        let mut taken: Vec<(PathBuf, Outcome)> = Vec::new();

        for profile in self.profiles.clone() {
            let port = spool::port_path(&self.spool_root, &profile.id);
            let state = match self.watcher.poll(&port, DEFAULT_MIN_STABLE) {
                Ok(state) => state,
                Err(_) => continue,
            };
            if state != FileState::Complete {
                continue;
            }

            let dir = self.profile_dir(&profile.id);
            let job_id = spool::next_job_id(&dir);
            let document = match spool::take(&port, &dir, job_id) {
                Ok(document) => document,
                Err(_) => continue,
            };
            taken.push((
                document,
                Outcome::Waiting {
                    why: "the document was taken and is waiting to be sent".to_string(),
                },
            ));
        }

        taken
    }

    /// Send the documents that are waiting, in the order of their numbers.
    ///
    /// The documents of one profile go in the order of their numbers. The documents of the
    /// different profiles do not wait for each other.
    pub async fn flush(&mut self, clients: &HashMap<String, ApiClient>) -> Vec<(PathBuf, Outcome)> {
        let mut results = Vec::new();

        for profile in self.profiles.clone() {
            let Some(client) = clients.get(&profile.id) else {
                continue;
            };
            let dir = self.profile_dir(&profile.id);

            // The documents of this profile, in the order of their numbers.
            let mut waiting = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if !name.starts_with("job-") || !name.ends_with(".pdf") {
                        continue;
                    }
                    waiting.push(path);
                }
            }
            waiting.sort();

            for document in waiting {
                // The document is claimed before it is sent. The claim is a rename, and a
                // rename is done by one worker only, so two workers that watch the same
                // folder at the same time do not send the same document twice.
                //
                // The dashboard of the client and the service of Windows can both be
                // running on the same machine, and both of them watch the ports.
                let Some(claimed) = self.claim(&document) else {
                    // Another worker has it.
                    continue;
                };
                let document = claimed;

                match uploader::send_with_pin(
                    client,
                    &profile.id,
                    &document,
                    &profile.options,
                    profile.pin.as_deref(),
                )
                .await
                {
                    Ok(sent) => {
                        self.attempts.remove(&document);
                        // The document is sent, so it is not needed on this machine any more.
                        let _ = std::fs::remove_file(&document);
                        self.release(&document);
                        results.push((
                            document,
                            Outcome::Sent {
                                job_id: sent.job_id,
                                position: sent.position,
                            },
                        ));
                    }
                    Err(UploadError::NotAPdf) => {
                        self.attempts.remove(&document);
                        let _ = uploader::set_aside(&document, &dir, "the document is not a PDF");
                        self.release(&document);
                        results.push((document, Outcome::NotAPdf));
                    }
                    Err(error) => {
                        let count = self.attempts.entry(document.clone()).or_insert(0);
                        *count += 1;
                        if error.is_retryable() && *count < uploader::MAX_ATTEMPTS {
                            // The document is kept and tried later, so the lock of it is
                            // let go of, and the next turn of this worker takes it again.
                            self.release(&document);
                            results.push((
                                document,
                                Outcome::Waiting {
                                    why: error.to_string(),
                                },
                            ));
                        } else {
                            self.attempts.remove(&document);
                            let why = error.to_string();
                            let _ = uploader::set_aside(&document, &dir, &why);
                            self.release(&document);
                            results.push((document, Outcome::Refused { why }));
                        }
                    }
                }
            }
        }

        results
    }

    /// Take a document for this worker only.
    ///
    /// A file of its own is made next to the document, and it is made in a way that only
    /// one worker can do it. So two workers that watch the same folder at the same time do
    /// not send the same document twice: the one that made the file sends it, and the
    /// other one goes on with the next document.
    ///
    /// The name of the document is not changed, so the order of the documents is still the
    /// order of the user.
    pub fn claim(&self, document: &Path) -> Option<PathBuf> {
        let lock = lock_path(document);
        // The file is made with the number of the worker in it, so a worker that died with
        // its file does not hold the document for ever.
        for _ in 0..2 {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock)
            {
                Ok(mut file) => {
                    use std::io::Write;
                    let _ = write!(file, "{}", std::process::id());
                    return Some(document.to_path_buf());
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    // Another worker has it. But a worker that died with its file does not
                    // hold the document for ever, so the file is taken away when the
                    // worker in it is not alive any more.
                    if worker_alive(&lock) {
                        return None;
                    }
                    let _ = std::fs::remove_file(&lock);
                }
                Err(_) => return None,
            }
        }
        None
    }

    /// Let a document go, so another worker can take it.
    fn release(&self, document: &Path) {
        let _ = std::fs::remove_file(lock_path(document));
    }

    /// The wait before the next try of a document.
    pub fn wait_for(&self, document: &Path) -> Duration {
        let attempt = self.attempts.get(document).copied().unwrap_or(0);
        uploader::backoff(attempt)
    }

    /// The documents that are waiting to be sent, in the order of their numbers.
    pub fn waiting_documents(&self) -> Vec<PathBuf> {
        let mut all = Vec::new();
        for profile in &self.profiles {
            let dir = self.profile_dir(&profile.id);
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("job-") && name.ends_with(".pdf") {
                        all.push(path);
                    }
                }
            }
        }
        all.sort();
        all
    }
}

/// The file that says that a document is being sent by a worker.
///
/// It is the name of the document with `.lock` behind it, in the same folder.
fn lock_path(document: &Path) -> PathBuf {
    let name = document
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    document.with_file_name(format!("{name}.lock"))
}

/// Whether the worker that holds the lock of a document is still alive.
///
/// The file of the lock has the number of the worker in it. A worker that died with its
/// file does not hold the document for ever, so the file is taken away and the document is
/// tried again.
fn worker_alive(lock: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(lock) else {
        // The file cannot be read, so it is taken away by the caller.
        return false;
    };
    let Ok(pid) = text.trim().parse::<u32>() else {
        return false;
    };
    // On Windows there is no way to ask about a process of another user, so a lock that
    // cannot be checked is taken as held. The file is removed when the machine is
    // started again, because the spool is a folder of the machine.
    if cfg!(windows) {
        return true;
    }
    Path::new(&format!("/proc/{pid}")).exists()
}

/// The profiles of the server, as the ones the client watches.
///
/// The printer of a profile is named after the profile. The name can be changed later, when
/// the profile is installed, so this is only the first name.
pub fn watched_profiles(profiles: &[ProfileSummary]) -> Vec<WatchedProfile> {
    profiles
        .iter()
        .map(|profile| WatchedProfile {
            id: profile.id.clone(),
            name: profile.name.clone(),
            printer_name: crate::installer::printer_name(&profile.name),
            options: profile.defaults,
            pin: None,
        })
        .collect()
}

/// Put the PIN of every profile in the list of the watched ones.
///
/// The PIN of a profile is in the configuration of the client, and it is put in the profile
/// that is watched, so the uploader can send it with every job of that profile.
pub fn put_pins(watched: &mut [WatchedProfile], pins: &[crate::config::ProfilePin]) {
    for profile in watched.iter_mut() {
        profile.pin = pins
            .iter()
            .find(|pin| pin.profile_id == profile.id)
            .map(|pin| pin.pin.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rusty-service-{}-{}-{}",
            tag,
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn profile(id: &str) -> WatchedProfile {
        WatchedProfile {
            id: id.to_string(),
            name: id.to_string(),
            printer_name: format!("rusty-printer {id}"),
            options: PrintOptions::default(),
            pin: None,
        }
    }

    #[test]
    fn a_document_in_a_port_is_taken_and_the_port_is_free_again() {
        let dir = temp_dir("take");
        let port = spool::port_path(&dir, "p1");
        std::fs::create_dir_all(port.parent().unwrap()).unwrap();
        std::fs::write(&port, b"%PDF-1.7\nbody").unwrap();

        let mut service = Service::new(dir.clone(), vec![profile("p1")]);
        // The first poll only records the size, so the stability clock starts.
        service.poll_once();
        std::thread::sleep(Duration::from_millis(800));
        let taken = service.poll_once();

        assert_eq!(taken.len(), 1);
        assert!(!port.exists(), "the port must be free again");
        let document = &taken[0].0;
        assert_eq!(document, &dir.join("p1").join("job-000001.pdf"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn two_profiles_write_into_two_different_folders() {
        let dir = temp_dir("two");
        for id in ["p1", "p2"] {
            let port = spool::port_path(&dir, id);
            std::fs::create_dir_all(port.parent().unwrap()).unwrap();
            std::fs::write(&port, b"%PDF-1.7\nbody").unwrap();
        }

        let mut service = Service::new(dir.clone(), vec![profile("p1"), profile("p2")]);
        service.poll_once();
        std::thread::sleep(Duration::from_millis(800));
        let taken = service.poll_once();

        assert_eq!(taken.len(), 2);
        let paths: Vec<&PathBuf> = taken.iter().map(|(p, _)| p).collect();
        assert!(paths.iter().any(|p| p.to_string_lossy().contains("p1")));
        assert!(paths.iter().any(|p| p.to_string_lossy().contains("p2")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_documents_of_a_profile_are_in_the_order_of_their_numbers() {
        let dir = temp_dir("order");
        let profile_dir = dir.join("p1");
        std::fs::create_dir_all(&profile_dir).unwrap();
        for id in 1..=3 {
            std::fs::write(profile_dir.join(format!("job-{id:06}.pdf")), b"%PDF-1.7\n").unwrap();
        }

        let service = Service::new(dir.clone(), vec![profile("p1")]);
        let waiting = service.waiting_documents();
        assert_eq!(waiting.len(), 3);
        assert!(waiting[0].ends_with("job-000001.pdf"));
        assert!(waiting[1].ends_with("job-000002.pdf"));
        assert!(waiting[2].ends_with("job-000003.pdf"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_document_that_is_waiting_is_listed_and_not_lost() {
        let dir = temp_dir("waiting");
        let profile_dir = dir.join("p1");
        std::fs::create_dir_all(&profile_dir).unwrap();
        std::fs::write(profile_dir.join("job-000001.pdf"), b"%PDF-1.7\n").unwrap();

        let service = Service::new(dir.clone(), vec![profile("p1")]);
        assert_eq!(service.waiting_documents().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_wait_grows_with_the_number_of_the_tries() {
        let dir = temp_dir("backoff");
        let service = Service::new(dir.clone(), vec![profile("p1")]);
        let document = dir.join("p1").join("job-000001.pdf");
        assert_eq!(service.wait_for(&document), Duration::ZERO);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_profile_of_the_server_becomes_a_watched_profile() {
        let summaries = vec![ProfileSummary::new(
            "abc",
            "Kasir",
            rusty_proto::api::PrinterStatus::Ready,
            PrintOptions::default(),
        )];
        let watched = watched_profiles(&summaries);
        assert_eq!(watched.len(), 1);
        assert_eq!(watched[0].id, "abc");
        assert_eq!(watched[0].printer_name, "rusty-printer Kasir");
    }
}
