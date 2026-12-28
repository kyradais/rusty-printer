//! The log of the program, in a file that a person can read.
//!
//! A person who takes the zip and opens the exe with the mouse sees a window of a console
//! that closes right away. When something goes wrong, there has to be a place where the
//! reason is written down, or the person is left with nothing.
//!
//! The log is a plain text file, one line per thing that happened, in the folder of the data
//! of the program. The name of it is `rusty-printer.log`.
//!
//! Writing a line that cannot be written is not a fault: the log is there to help, and the
//! program must keep running even when the log is not there.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The file where the lines are written.
static FILE: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();

/// The path of the file, so that the path can be said to the person.
static PATH: OnceLock<PathBuf> = OnceLock::new();

/// Say where the log is written, and open the file for writing.
///
/// It is called once, when the program starts. The lines that are written before this call
/// go to the screen of the console and nowhere else.
pub fn open(path: PathBuf) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    let _ = FILE.set(Mutex::new(file));
    let _ = PATH.set(path);
}

/// The path of the log, when the log is open.
pub fn path() -> Option<PathBuf> {
    PATH.get().cloned()
}

/// Write one line in the log and on the screen of the console.
///
/// The text of the line is put on the screen always, so a person who runs the program from
/// a command line sees it right away.
pub fn line(text: &str) {
    let stamped = format!("[{}] {text}", timestamp());
    eprintln!("{stamped}");

    // The file that is open is used, and not the path, or the line is written twice: once
    // in the open file and once in a new file of the same path.
    if let Some(lock) = FILE.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{stamped}");
                let _ = file.flush();
            }
        }
    }
}

/// Write a fault in the log.
///
/// A fault is a thing that went wrong and that stopped the program. It is written in the log
/// and on the screen, and the program goes on afterwards, because a fault in one part of the
/// program must not take the rest of it down.
pub fn fault(text: &str) {
    line(&format!("fault: {text}"));
}

/// The time of now, in a text that a person can read.
fn timestamp() -> String {
    // The time of the system is taken without a library of dates, so the log has no
    // dependency and the program starts fast.
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", seconds)
}

/// Where the log of the program is, when the program keeps its data in the given folder.
pub fn path_in(data_dir: &Path) -> PathBuf {
    data_dir.join("rusty-printer.log")
}
