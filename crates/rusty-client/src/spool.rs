//! The core of the Plan C intake: the spool watcher.
//!
//! The client installs one Windows printer per profile. Each printer has its own
//! file port, so each profile has its own folder in the spool:
//!
//! ```text
//! <spool>/<profile_id>/out.pdf      <- the port the driver writes to
//! <spool>/<profile_id>/job-000123.pdf <- a document the watcher already took
//! ```
//!
//! The rules of BLUEPRINT §5.5:
//!
//! 1. The document is only taken once it is complete.
//! 2. It is moved, never copied, so the port is free for the next job.
//! 3. The move is atomic, so a document can never be half-read.
//!
//! "Complete" is decided by two signals, because neither alone is enough:
//!
//! - **The writer has let go.** On Windows the spooler keeps a handle on the file while it
//!   writes. Opening it with a share mode of 0 fails with a sharing violation until the write
//!   is done. That is the authoritative signal.
//! - **The size stopped changing.** The fallback, and the only signal on other platforms.
//!
//! Both signals are needed: the size can sit still for a moment in the middle of a write, and
//! the handle can be released before the last bytes are flushed.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::fs::OpenOptions;
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;

/// How long the size of a file must not change before the file is called complete.
pub const DEFAULT_MIN_STABLE: Duration = Duration::from_millis(700);

/// The name of the file port inside a profile folder.
pub const PORT_FILE_NAME: &str = "out.pdf";

/// What the watcher thinks about a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// The file is not there. The port is free.
    Missing,
    /// The file is there but is not finished yet.
    Growing,
    /// The file is finished and can be taken.
    Complete,
}

/// What the watcher remembers about one file between two polls.
#[derive(Debug, Clone)]
struct Observation {
    size: u64,
    unchanged_since: Instant,
}

/// Watches the file ports of the installed profiles.
#[derive(Debug, Default)]
pub struct Watcher {
    seen: HashMap<PathBuf, Observation>,
}

impl Watcher {
    /// Creates a watcher with no memory.
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks at one port file and says what it is.
    ///
    /// The memory of the previous poll is what makes "the size stopped changing" possible, so
    /// the same path has to be polled again later.
    pub fn poll(&mut self, port_path: &Path, min_stable: Duration) -> io::Result<FileState> {
        let meta = match fs::metadata(port_path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                self.seen.remove(port_path);
                return Ok(FileState::Missing);
            }
            Err(e) => return Err(e),
        };

        let now = Instant::now();
        let entry = self
            .seen
            .entry(port_path.to_path_buf())
            .or_insert(Observation {
                size: meta.len(),
                unchanged_since: now,
            });

        if entry.size != meta.len() {
            entry.size = meta.len();
            entry.unchanged_since = now;
        }

        // The authoritative signal: the writer still holds the file.
        if writer_holds_handle(port_path) {
            return Ok(FileState::Growing);
        }

        let stable = entry.unchanged_since.elapsed() >= min_stable;
        Ok(if stable {
            FileState::Complete
        } else {
            FileState::Growing
        })
    }

    /// Forgets a file, so the next poll starts its stability clock over.
    pub fn forget(&mut self, port_path: &Path) {
        self.seen.remove(port_path);
    }
}

/// The number of the next job that is free in a profile folder.
///
/// The job number has to be unique over the whole life of the profile, not just over one run.
/// A rename on Windows overwrites the file that is already there, so a number that was used
/// before would destroy the document of that older job.
pub fn next_job_id(profile_dir: &Path) -> u64 {
    let mut highest = 0;
    if let Ok(entries) = fs::read_dir(profile_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(rest) = name.strip_prefix("job-") {
                if let Some(num) = rest.strip_suffix(".pdf") {
                    if let Ok(n) = num.parse::<u64>() {
                        highest = highest.max(n);
                    }
                }
            }
        }
    }
    highest + 1
}

/// Moves a finished document out of the port and into the profile folder.
///
/// The move is a **rename**, so the document can never be read half-written and the port is
/// free again at once. A copy is only used when the rename fails because the two paths are on
/// different volumes, which cannot happen inside one spool, but is handled anyway.
///
/// A name that is already taken is never overwritten. The next free number is used instead,
/// so an older document cannot be destroyed.
pub fn take(port_path: &Path, profile_dir: &Path, job_id: u64) -> io::Result<PathBuf> {
    fs::create_dir_all(profile_dir)?;
    let mut id = job_id;
    let mut target = profile_dir.join(format!("job-{id:06}.pdf"));
    while target.exists() {
        id += 1;
        target = profile_dir.join(format!("job-{id:06}.pdf"));
    }

    match fs::rename(port_path, &target) {
        Ok(()) => Ok(target),
        Err(rename_err) => {
            // ERROR_NOT_SAME_DEVICE (17) and ERROR_CANT_MAKE (82) mean the rename cannot work
            // across the two paths. Copying is safe here, because the caller only calls this on a
            // file the watcher already called complete.
            let raw = rename_err.raw_os_error().unwrap_or(0);
            if raw != 17 && raw != 82 {
                return Err(rename_err);
            }
            fs::copy(port_path, &target)?;
            fs::remove_file(port_path)?;
            Ok(target)
        }
    }
}

/// Reads the first bytes of a document, to check that it really is a PDF.
///
/// Returns the first 8 bytes, or an empty vector when the file is empty.
pub fn head(path: &Path, len: usize) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut buf = vec![0u8; len];
    let mut file = fs::File::open(path)?;
    let mut filled = 0;
    while filled < len {
        let n = file.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    buf.truncate(filled);
    Ok(buf)
}

/// Says whether a file starts with the PDF magic.
pub fn looks_like_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

/// Whether the writer still holds the file open.
///
/// On Windows the spooler keeps a handle on the file while it writes it, and it shares that
/// handle with everybody else. Opening the file with a share mode of 0 fails with a sharing
/// violation until the write is done. On other platforms this is always false, and the size
/// check carries the whole job.
#[cfg(windows)]
fn writer_holds_handle(path: &Path) -> bool {
    match OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(path)
    {
        Ok(_) => false,
        Err(e) => {
            // ERROR_SHARING_VIOLATION (32) and ERROR_LOCK_VIOLATION (33) mean the writer has it.
            // Any other error means we simply cannot tell, so we do not block the job on it.
            matches!(e.raw_os_error(), Some(32) | Some(33))
        }
    }
}

#[cfg(not(windows))]
fn writer_holds_handle(_path: &Path) -> bool {
    false
}

/// The profile folder of a profile id inside the spool.
pub fn profile_dir(spool_root: &Path, profile_id: &str) -> PathBuf {
    spool_root.join(profile_id)
}

/// The port file of a profile inside the spool.
pub fn port_path(spool_root: &Path, profile_id: &str) -> PathBuf {
    profile_dir(spool_root, profile_id).join(PORT_FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rusty-spool-{}-{}-{}",
            tag,
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_file_is_missing() {
        let dir = temp_dir("missing");
        let mut watcher = Watcher::new();
        let path = dir.join("out.pdf");
        assert_eq!(
            watcher.poll(&path, Duration::from_millis(0)).unwrap(),
            FileState::Missing
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_new_file_is_growing_then_complete() {
        let dir = temp_dir("grow");
        let path = dir.join("out.pdf");
        fs::write(&path, b"%PDF-1.4\n").unwrap();

        let mut watcher = Watcher::new();
        // First poll records the size, so the stability clock starts now.
        assert_eq!(
            watcher.poll(&path, Duration::from_millis(0)).unwrap(),
            FileState::Complete
        );

        // A change restarts the clock.
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"more").unwrap();
        drop(f);
        assert_eq!(
            watcher.poll(&path, Duration::from_secs(60)).unwrap(),
            FileState::Growing
        );
        assert_eq!(
            watcher.poll(&path, Duration::from_secs(60)).unwrap(),
            FileState::Growing
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn take_moves_the_file_and_frees_the_port() {
        let dir = temp_dir("take");
        let port = dir.join("out.pdf");
        fs::write(&port, b"%PDF-1.4\nbody").unwrap();

        let profile = dir.join("p1");
        let taken = take(&port, &profile, 7).unwrap();

        assert_eq!(taken, profile.join("job-000007.pdf"));
        assert!(!port.exists(), "the port must be free again");
        assert_eq!(fs::read(&taken).unwrap(), b"%PDF-1.4\nbody");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn two_profiles_never_share_a_file() {
        let dir = temp_dir("profiles");
        let a = port_path(&dir, "a");
        let b = port_path(&dir, "b");
        fs::create_dir_all(a.parent().unwrap()).unwrap();
        fs::create_dir_all(b.parent().unwrap()).unwrap();
        fs::write(&a, b"a").unwrap();
        fs::write(&b, b"b").unwrap();
        assert_ne!(a, b);

        let taken_a = take(&a, &profile_dir(&dir, "a"), 1).unwrap();
        let taken_b = take(&b, &profile_dir(&dir, "b"), 2).unwrap();
        assert_eq!(fs::read(&taken_a).unwrap(), b"a");
        assert_eq!(fs::read(&taken_b).unwrap(), b"b");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_job_number_continues_where_the_folder_was_left() {
        let dir = temp_dir("nextid");
        let profile = dir.join("p1");
        fs::create_dir_all(&profile).unwrap();

        // A fresh folder starts at 1.
        assert_eq!(next_job_id(&profile), 1);

        // A restart of the client must not reuse a number. On Windows a rename overwrites
        // the file that is already there, so reusing a number would destroy that document.
        fs::write(profile.join("job-000001.pdf"), b"first").unwrap();
        assert_eq!(next_job_id(&profile), 2);

        // A gap does not matter, the highest number counts.
        fs::write(profile.join("job-000007.pdf"), b"seventh").unwrap();
        assert_eq!(next_job_id(&profile), 8);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_old_document_is_never_overwritten() {
        let dir = temp_dir("nooverwrite");
        let port = dir.join("out.pdf");
        let profile = dir.join("p1");
        fs::create_dir_all(&profile).unwrap();
        fs::write(&port, b"%PDF-1.4\nnew").unwrap();
        fs::write(profile.join("job-000001.pdf"), b"%PDF-1.4\nold").unwrap();

        let taken = take(&port, &profile, 1).unwrap();
        assert_eq!(taken, profile.join("job-000002.pdf"));
        assert_eq!(
            fs::read(profile.join("job-000001.pdf")).unwrap(),
            b"%PDF-1.4\nold",
            "the old document must still be there"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pdf_magic_is_recognised() {
        assert!(!looks_like_pdf(
            &head(Path::new("/dev/null"), 8).unwrap_or_default()
        ));
        assert!(looks_like_pdf(b"%PDF-1.4"));
        assert!(!looks_like_pdf(b"not a pdf"));
    }
}
