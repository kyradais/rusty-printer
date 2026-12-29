//! The watching of the ports and the sending of the documents.
//!
//! This is the part of the service that lives in the loop: it looks at the file ports of the
//! profiles, takes the documents that are finished, and hands them to the uploader.
//!
//! The rules of BLUEPRINT §5.5 are the rules of this loop:
//!
//! 1. A document is only taken once it is complete.
//! 2. It is moved, never copied, so the port is free for the next job at once.
//! 3. The move is a rename, so a document can never be read half-written.
//!
//! The logic of the watcher itself is in [`crate::spool`], and the logic of the sending is in
//! [`crate::uploader`]. This module is the loop that puts the two together, and it is the
//! part that has to survive a restart of the service: a document that is on the disk when the
//! service starts is sent as well.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::api_client::ApiClient;
use crate::service::{Outcome, Service, WatchedProfile};

/// The loop that watches the ports and sends the documents.
pub struct WatcherLoop {
    /// The service that does the work.
    service: Service,
    /// The clients of the servers, one per profile.
    clients: HashMap<String, ApiClient>,
    /// How often the ports are looked at.
    poll: Duration,
}

impl WatcherLoop {
    /// A loop over the given profiles.
    pub fn new(spool_root: PathBuf, profiles: Vec<WatchedProfile>, poll: Duration) -> Self {
        Self {
            service: Service::new(spool_root, profiles),
            clients: HashMap::new(),
            poll,
        }
    }

    /// The service inside the loop.
    pub fn service(&self) -> &Service {
        &self.service
    }

    /// The service inside the loop, ready to be changed.
    pub fn service_mut(&mut self) -> &mut Service {
        &mut self.service
    }

    /// Give the client of the server of a profile.
    pub fn set_client(&mut self, profile_id: impl Into<String>, client: ApiClient) {
        self.clients.insert(profile_id.into(), client);
    }

    /// How often the ports are looked at.
    pub fn poll_interval(&self) -> Duration {
        self.poll
    }

    /// One turn of the loop: take the documents that are finished, and send what is waiting.
    ///
    /// The documents that are taken are sent right away, and the documents that were already
    /// waiting are sent after them. The order of the documents of one profile is kept.
    pub async fn turn(&mut self) -> Vec<(PathBuf, Outcome)> {
        let mut results = self.service.poll_once();

        // The documents that were taken are sent first, and the ones that were waiting after
        // them. The uploader sorts them by their number, so the order of the user is kept.
        let mut sent = self.service.flush(&self.clients).await;
        results.append(&mut sent);
        results
    }

    /// The wait before the next turn.
    ///
    /// The turn comes early when there is something to send, and it waits longer when the
    /// server cannot be reached, so a server that is down does not turn into a thousand
    /// turns a minute.
    pub fn next_wait(&self) -> Duration {
        let mut wait = self.poll;
        for profile in self.service.profiles() {
            let dir = self.service.profile_dir(&profile.id);
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("job-") && name.ends_with(".pdf") {
                        let backoff = self.service.wait_for(&path);
                        if backoff > wait {
                            wait = backoff;
                        }
                    }
                }
            }
        }
        wait.min(Duration::from_secs(60))
    }

    /// The documents that are waiting to be sent.
    pub fn waiting_documents(&self) -> Vec<PathBuf> {
        self.service.waiting_documents()
    }

    /// Change the profiles that are watched.
    ///
    /// The profiles of a server come and go: a profile is made while the client is running,
    /// and a server can be taken away. So the list of the watched profiles is brought up to
    /// date from time to time, and the printers that were installed are the ones that are
    /// watched.
    pub fn set_profiles(&mut self, profiles: Vec<WatchedProfile>) {
        self.service.set_profiles(profiles);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_proto::options::PrintOptions;
    use std::time::Instant;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rusty-loop-{}-{}-{}",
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

    #[tokio::test]
    async fn a_turn_takes_the_document_and_puts_it_in_the_line() {
        let dir = temp_dir("turn");
        let port = crate::spool::port_path(&dir, "p1");
        std::fs::create_dir_all(port.parent().unwrap()).unwrap();
        std::fs::write(&port, b"%PDF-1.7\nbody").unwrap();

        let mut loop_ =
            WatcherLoop::new(dir.clone(), vec![profile("p1")], Duration::from_millis(100));
        loop_.turn().await;
        std::thread::sleep(Duration::from_millis(800));
        let results = loop_.turn().await;

        assert_eq!(results.len(), 1);
        assert!(matches!(results[0].1, Outcome::Waiting { .. }));
        assert_eq!(loop_.waiting_documents().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn a_document_that_is_already_on_the_disk_is_picked_up_after_a_restart() {
        let dir = temp_dir("restart");
        let profile_dir = dir.join("p1");
        std::fs::create_dir_all(&profile_dir).unwrap();
        std::fs::write(profile_dir.join("job-000001.pdf"), b"%PDF-1.7\n").unwrap();

        // A new service, as after a restart of the computer.
        let loop_ = WatcherLoop::new(dir.clone(), vec![profile("p1")], Duration::from_millis(100));
        assert_eq!(loop_.waiting_documents().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn the_wait_is_not_longer_than_a_minute() {
        let dir = temp_dir("wait");
        let loop_ = WatcherLoop::new(dir.clone(), vec![profile("p1")], Duration::from_millis(100));
        assert!(loop_.next_wait() <= Duration::from_secs(60));
        std::fs::remove_dir_all(&dir).ok();
    }
}
