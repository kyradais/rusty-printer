//! The queue of the server (BLUEPRINT §5.4).
//!
//! One worker task per profile, FIFO by the number of the job, one job at a time per profile.
//! The jobs of two profiles do not wait for each other, so two printers print at the same
//! time.
//!
//! Nothing here prints. The queue only keeps the jobs, says what is next and says what
//! happened. The printing is the job of the worker, and the printing itself is the job of the
//! backend.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tokio::sync::Notify;

use rusty_proto::options::PrintOptions;

use crate::backend::{PrintBackend, PrinterInfo};
use crate::db::{self, Job};

/// Why a job could not be put in the queue.
#[derive(Debug)]
pub enum QueueError {
    /// The database said no.
    Db(String),
    /// The document could not be written down.
    Io(String),
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueueError::Db(why) => write!(f, "the database said no: {why}"),
            QueueError::Io(why) => write!(f, "the document could not be kept: {why}"),
        }
    }
}

impl std::error::Error for QueueError {}

/// The queue of the server.
pub struct Queue {
    /// The database of the server.
    db: Arc<Mutex<Connection>>,
    /// The way the server prints.
    backend: Arc<dyn PrintBackend>,
    /// The folder where the documents of the jobs live.
    spool: PathBuf,
    /// What is known about the printers of the machine.
    ///
    /// The list is kept here so that the answer to a job does not have to ask the print
    /// system every time, because on Windows that means starting PowerShell.
    printers: Arc<Mutex<HashMap<String, PrinterInfo>>>,
    /// The thing that wakes a worker up when there is work for it.
    notify: Arc<Mutex<HashMap<String, Arc<Notify>>>>,
    /// How many times a job is tried before it is given up on.
    pub max_attempts: u32,
    /// How long the worker waits before it tries again after a failure.
    pub backoff: std::time::Duration,
    /// How many days the document of a job is kept after the job is done.
    pub retention_days: u32,
}

impl Queue {
    /// Make a queue.
    pub fn new(db: Arc<Mutex<Connection>>, backend: Arc<dyn PrintBackend>, spool: PathBuf) -> Self {
        Self {
            db,
            backend,
            spool,
            printers: Arc::new(Mutex::new(HashMap::new())),
            notify: Arc::new(Mutex::new(HashMap::new())),
            max_attempts: 10,
            backoff: std::time::Duration::from_secs(5),
            retention_days: 7,
        }
    }

    /// The backend of the queue.
    pub fn backend(&self) -> &Arc<dyn PrintBackend> {
        &self.backend
    }

    /// The folder where the documents of the jobs live.
    pub fn spool_dir(&self) -> &std::path::Path {
        &self.spool
    }

    /// The thing that wakes a worker up when there is work for its profile.
    pub fn notify_for(&self, profile_id: &str) -> Arc<Notify> {
        let mut map = self
            .notify
            .lock()
            .expect("the lock of the map is not poisoned");
        map.entry(profile_id.to_string())
            .or_insert_with(|| Arc::new(Notify::new()))
            .clone()
    }

    /// Put a job in the queue.
    ///
    /// The document is written in the spool folder first and the job is written in the
    /// database after it, so a worker never sees a job whose document is not there yet.
    pub fn enqueue(
        &self,
        profile_id: &str,
        client_id: &str,
        doc_name: Option<String>,
        format: Option<String>,
        document: &[u8],
        options: PrintOptions,
    ) -> Result<(Job, usize), QueueError> {
        let folder = self.spool.join(profile_id);
        std::fs::create_dir_all(&folder).map_err(|e| QueueError::Io(e.to_string()))?;

        // The name of the file is a number of its own and not the name of the document, so
        // nothing that comes from outside can end up in a path.
        let file_name = format!("{}.pdf", db::new_id());
        let path = folder.join(&file_name);
        std::fs::write(&path, document).map_err(|e| QueueError::Io(e.to_string()))?;

        let job = Job {
            id: 0,
            profile_id: profile_id.to_string(),
            client_id: client_id.to_string(),
            doc_name,
            format,
            bytes: Some(document.len() as i64),
            options,
            applied: None,
            state: "queued".to_string(),
            reason: None,
            spool_path: Some(path.display().to_string()),
            attempts: 0,
            not_before: 0,
            created_at: crate::api::now(),
            started_at: None,
            finished_at: None,
        };

        let id = {
            let db = self
                .db
                .lock()
                .expect("the lock of the database is not poisoned");
            db::insert_job(&db, &job).map_err(|e| QueueError::Db(e.to_string()))?
        };

        let job = self.job(id).ok_or_else(|| {
            QueueError::Db(format!(
                "the job '{id}' is not in the database right after it was put in"
            ))
        })?;
        let position = self.position(id);

        // The worker of this profile has to know that there is work now.
        self.notify_for(profile_id).notify_one();

        Ok((job, position))
    }

    /// Read one job.
    pub fn job(&self, id: i64) -> Option<Job> {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::get_job(&db, id).ok().flatten()
    }

    /// How many jobs are in front of this one in its profile.
    ///
    /// A job that is not waiting has no place in the line, so it gets zero.
    pub fn position(&self, id: i64) -> usize {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::job_position(&db, id).unwrap_or(0)
    }

    /// Take the next job of a profile and mark it as being printed.
    ///
    /// The jobs are taken in the order of their number, so the first one that was put in the
    /// queue is the first one that is printed.
    pub fn claim_next(&self, profile_id: &str) -> Option<Job> {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::claim_next_job(&db, profile_id).ok().flatten()
    }

    /// Say that a job is done.
    pub fn finish(
        &self,
        id: i64,
        state: &str,
        reason: Option<String>,
        applied: Option<PrintOptions>,
    ) {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        let _ = db::set_job_state(&db, id, state, reason.as_deref(), applied.as_ref());
    }

    /// Say that a job failed and has to be tried again.
    pub fn requeue(&self, id: i64, reason: &str) {
        self.requeue_after(id, reason, self.backoff);
    }

    /// Put a job back in the queue, and say that it is not to be taken before a certain
    /// moment.
    ///
    /// The wait grows with the number of tries, so a printer that is offline for a long time
    /// is not asked at full speed.
    pub fn requeue_after(&self, id: i64, reason: &str, wait: std::time::Duration) {
        let attempts = self.job(id).map(|job| job.attempts).unwrap_or(1);
        let wait = wait.as_secs().saturating_mul(attempts as u64).min(300);
        let not_before = crate::api::now_seconds() + wait;

        {
            let db = self
                .db
                .lock()
                .expect("the lock of the database is not poisoned");
            if let Err(error) = db::set_job_not_before(&db, id, not_before) {
                eprintln!("the wait of the job {id} is not written: {error}");
            }
        }

        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        let _ = db::set_job_state(&db, id, "queued", Some(reason), None);
    }

    /// Take the wait of a job away, so it can be taken right away.
    ///
    /// It is what the admin does when it retries a job that failed.
    pub fn clear_wait(&self, id: i64) {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        if let Err(error) = db::set_job_not_before(&db, id, 0) {
            eprintln!("the wait of the job {id} is not taken away: {error}");
        }
    }

    /// Cancel a job that is still waiting.
    ///
    /// It gives back whether the job was waiting. A job that is being printed is not
    /// cancelled, because the backend cannot stop a print that has already started.
    pub fn cancel(&self, id: i64) -> Result<bool, QueueError> {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::cancel_job(&db, id).map_err(|e| QueueError::Db(e.to_string()))
    }

    /// Put the jobs that were being printed back in the queue.
    ///
    /// This is what happens when the server starts: a job that was being printed when the
    /// server stopped did not finish, so it has to be printed again. Nothing is lost.
    pub fn recover(&self) -> usize {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::requeue_printing_jobs(&db).unwrap_or(0)
    }

    /// Read what is known about the printers of the machine.
    ///
    /// The list is asked for once and then kept, because on Windows asking for it means
    /// starting PowerShell, and that is too slow to do for every job.
    pub fn refresh_printers(&self) {
        if let Ok(list) = self.backend.list_printers() {
            let mut map = self
                .printers
                .lock()
                .expect("the lock of the map is not poisoned");
            map.clear();
            for printer in list {
                map.insert(printer.name.clone(), printer);
            }
        }
    }

    /// What is known about one printer.
    pub fn printer(&self, name: &str) -> Option<PrinterInfo> {
        let map = self
            .printers
            .lock()
            .expect("the lock of the map is not poisoned");
        map.get(name).cloned()
    }

    /// The options that the server will really use for a job.
    ///
    /// The server is the supervisor (BLUEPRINT §5.4): the paper of the printer wins over the
    /// paper that was asked for, and the duplex of the printer wins over the duplex that was
    /// asked for. When nothing is known about the printer yet, the request is used as it is.
    pub fn supervise(
        &self,
        printer_name: &str,
        options: &PrintOptions,
    ) -> (PrintOptions, Vec<String>) {
        match self.printer(printer_name) {
            Some(printer) => self.backend.supervise(&printer, options),
            None => (*options, Vec::new()),
        }
    }

    /// Take the documents of the jobs that are done away.
    ///
    /// The rows of the jobs stay, because the history is worth more than the document. Only
    /// the document is taken away, and only when it is older than the time that is kept.
    pub fn retention(&self) {
        let db = self
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        let Ok(old) = db::list_finished_jobs_older_than(&db, self.retention_days) else {
            return;
        };
        for job in old {
            if let Some(path) = job.spool_path {
                let _ = std::fs::remove_file(path);
            }
            let _ = db::clear_spool_path(&db, job.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::fake::FakePrintBackend;

    /// A queue with a database of its own.
    fn queue(name: &str) -> (Queue, PathBuf) {
        let dir = std::env::temp_dir().join(format!("rusty-queue-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");
        let connection = db::open(&dir.join("rusty-printer.db")).expect("the database opens");
        let backend = Arc::new(FakePrintBackend::new(dir.join("printed")));
        let queue = Queue::new(Arc::new(Mutex::new(connection)), backend, dir.join("spool"));
        (queue, dir)
    }

    #[test]
    fn a_job_lands_in_the_queue_with_its_document() {
        let (queue, dir) = queue("lands");
        let (job, position) = queue
            .enqueue(
                "p1",
                "c1",
                Some("struk.pdf".into()),
                Some("application/pdf".into()),
                b"%PDF-1.4",
                PrintOptions::default(),
            )
            .expect("the job goes in");
        assert_eq!(job.state, "queued");
        assert_eq!(position, 1, "the first job is first in the line");
        let path = PathBuf::from(job.spool_path.expect("the path is there"));
        assert!(path.exists(), "the document must be on the disk");
        assert_eq!(std::fs::read(&path).unwrap(), b"%PDF-1.4");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_jobs_of_a_profile_are_taken_in_the_order_they_came_in() {
        let (queue, dir) = queue("order");
        let (first, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        let (second, position) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        assert_eq!(position, 2, "the second job is second in the line");

        let taken = queue.claim_next("p1").expect("a job is taken");
        assert_eq!(taken.id, first.id, "the first job comes first");
        assert_eq!(taken.state, "printing");
        let taken = queue.claim_next("p1").expect("a job is taken");
        assert_eq!(taken.id, second.id);
        assert!(queue.claim_next("p1").is_none(), "there is nothing left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_jobs_of_two_profiles_do_not_wait_for_each_other() {
        let (queue, dir) = queue("two-profiles");
        queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        queue
            .enqueue("p2", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        assert!(queue.claim_next("p1").is_some());
        assert!(queue.claim_next("p2").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_job_that_was_being_printed_goes_back_in_the_queue_when_the_server_starts() {
        let (queue, dir) = queue("recover");
        let (job, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        queue.claim_next("p1").expect("a job is taken");

        assert_eq!(queue.recover(), 1, "one job has to go back in the queue");
        let back = queue.job(job.id).expect("the job is there");
        assert_eq!(back.state, "queued");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_waiting_job_can_be_cancelled() {
        let (queue, dir) = queue("cancel");
        let (job, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        assert!(queue.cancel(job.id).expect("the cancel works"));
        let canceled = queue.job(job.id).expect("the job is there");
        assert_eq!(canceled.state, "canceled");
        assert!(
            queue.claim_next("p1").is_none(),
            "a cancelled job is not printed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_job_that_is_being_printed_is_not_cancelled() {
        let (queue, dir) = queue("cancel-printing");
        let (job, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        queue.claim_next("p1").expect("a job is taken");
        assert!(!queue.cancel(job.id).expect("the cancel is answered"));
        let printing = queue.job(job.id).expect("the job is there");
        assert_eq!(printing.state, "printing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
