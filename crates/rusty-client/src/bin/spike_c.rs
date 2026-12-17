//! S02b spike: the Plan C file-drop intake.
//!
//! This binary exists only to answer the questions of BLUEPRINT S02b. It is not part of the
//! product and it must not grow into one.
//!
//! It watches the file ports of the installed profiles and takes every finished document out of
//! its port, so the answer to "does the document arrive at all, and does it arrive intact" is
//! written down as a log instead of a guess.
//!
//! Run it:
//!
//! ```text
//! cargo run -p rusty-client --bin spike_c -- --spool ./spool --profile kasir
//! cargo run -p rusty-client --bin spike_c -- --spool ./spool --profile kasir --profile struk
//! ```
//!
//! Every line it writes goes to stdout and to `spike-c/spike-c.log`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusty_client::spool::{self, FileState, Watcher};

/// How often the watcher looks at the ports.
const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// The log file, next to the spool.
const LOG_NAME: &str = "spike-c.log";

struct Log {
    file: Mutex<Option<std::fs::File>>,
    start: Instant,
}

impl Log {
    fn new(path: &Path) -> Self {
        let file = OpenOptions::new().create(true).append(true).open(path).ok();
        Self {
            file: Mutex::new(file),
            start: Instant::now(),
        }
    }

    fn write(&self, line: &str) {
        let elapsed = self.start.elapsed().as_millis();
        let text = format!("[{elapsed:>8} ms] {line}");
        println!("{text}");
        if let Ok(mut guard) = self.file.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{text}");
                let _ = file.flush();
            }
        }
    }
}

struct Args {
    spool: PathBuf,
    profiles: Vec<String>,
    min_stable_ms: u64,
    log: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut spool = PathBuf::from("./spool");
    let mut profiles: Vec<String> = Vec::new();
    let mut min_stable_ms = spool::DEFAULT_MIN_STABLE.as_millis() as u64;
    let mut log: Option<PathBuf> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--spool" => {
                spool = PathBuf::from(args.next().ok_or("--spool needs a path")?);
            }
            "--profile" => {
                let id = args.next().ok_or("--profile needs an id")?;
                profiles.push(id);
            }
            "--min-stable" => {
                let v = args.next().ok_or("--min-stable needs milliseconds")?;
                min_stable_ms = v
                    .parse()
                    .map_err(|_| format!("--min-stable wants a number, got {v}"))?;
            }
            "--log" => {
                log = Some(PathBuf::from(args.next().ok_or("--log needs a path")?));
            }
            "--help" | "-h" => {
                println!(
                    "spike_c --spool <dir> --profile <id> [--profile <id> ...] \
                     [--min-stable <ms>] [--log <file>]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }

    if profiles.is_empty() {
        return Err("at least one --profile is needed".into());
    }

    Ok(Args {
        spool,
        profiles,
        min_stable_ms,
        log,
    })
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("spike_c: {e}");
            std::process::exit(2);
        }
    };

    fs::create_dir_all(&args.spool).expect("the spool folder must be creatable");
    for profile in &args.profiles {
        let dir = spool::profile_dir(&args.spool, profile);
        fs::create_dir_all(&dir).expect("the profile folder must be creatable");
    }

    // The log goes where the caller asked for it, so it lands in the result folder and
    // survives a crash of the run script.
    let log_path = args
        .log
        .clone()
        .unwrap_or_else(|| args.spool.join(LOG_NAME));
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let log = Log::new(&log_path);

    log.write(&format!(
        "spike_c starts. spool={} profiles={:?} min_stable={}ms",
        args.spool.display(),
        args.profiles,
        args.min_stable_ms
    ));
    log.write(&format!(
        "the machine this runs on: {}",
        std::env::consts::OS
    ));

    let mut watcher = Watcher::new();
    let min_stable = Duration::from_millis(args.min_stable_ms);
    // The job number is per profile, and it continues where the folder was left. A restart
    // of the client must not reuse a number, because the rename overwrites the file that is
    // already there.
    let mut job_ids: HashMap<String, u64> = args
        .profiles
        .iter()
        .map(|p| {
            let dir = spool::profile_dir(&args.spool, p);
            (p.clone(), spool::next_job_id(&dir))
        })
        .collect();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    let mut ports_seen: HashSet<String> = HashSet::new();

    loop {
        for profile in &args.profiles {
            let port = spool::port_path(&args.spool, profile);

            if !ports_seen.contains(profile) && port.exists() {
                ports_seen.insert(profile.clone());
                log.write(&format!(
                    "the port file of profile {profile} appeared: {}",
                    port.display()
                ));
            }

            match watcher.poll(&port, min_stable) {
                Ok(FileState::Missing) => {}
                Ok(FileState::Growing) => {}
                Ok(FileState::Complete) => {
                    let dir = spool::profile_dir(&args.spool, profile);
                    let job_id = {
                        let slot = job_ids.entry(profile.clone()).or_insert(1);
                        let id = *slot;
                        *slot = id + 1;
                        id
                    };
                    let before = fs::metadata(&port).map(|m| m.len()).unwrap_or(0);
                    log.write(&format!(
                        "profile {profile}: the document is complete ({before} bytes), taking it"
                    ));

                    match spool::take(&port, &dir, job_id) {
                        Ok(taken_path) => {
                            let size = fs::metadata(&taken_path).map(|m| m.len()).unwrap_or(0);
                            let head = spool::head(&taken_path, 16).unwrap_or_default();
                            let is_pdf = spool::looks_like_pdf(&head);
                            log.write(&format!(
                                "profile {profile}: taken job {job_id} -> {} ({size} bytes) pdf={is_pdf}",
                                taken_path.display()
                            ));
                            log.write(&format!(
                                "profile {profile}: job {job_id} starts with {:02X?}",
                                head
                            ));
                            taken.insert(taken_path);
                            watcher.forget(&port);
                        }
                        Err(e) => {
                            log.write(&format!(
                                "profile {profile}: taking the document failed: {e}"
                            ));
                        }
                    }
                }
                Err(e) => {
                    log.write(&format!(
                        "profile {profile}: looking at the port failed: {e}"
                    ));
                }
            }
        }

        std::thread::sleep(POLL_INTERVAL);
    }
}
