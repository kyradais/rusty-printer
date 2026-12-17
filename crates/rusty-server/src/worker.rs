//! The workers of the server (BLUEPRINT §5.4).
//!
//! One worker per profile. It waits for work, takes the next job of its profile and prints
//! it. The workers of two profiles do not wait for each other, so two printers print at the
//! same time.
//!
//! A print that fails does not lose the job. The job goes back in the queue and is tried
//! again, and after a few tries it is given up on and marked as failed with the reason why.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

use crate::backend::PrintError;
use crate::db::Job;
use crate::queue::Queue;

/// The worker of one profile.
pub struct Worker {
    /// The queue it takes its work from.
    queue: Arc<Queue>,
    /// The profile it works for.
    profile_id: String,
    /// The name of the printer behind the profile.
    printer: String,
    /// The thing that wakes the worker up when there is work.
    notify: Arc<Notify>,
}

impl Worker {
    /// Make a worker for a profile.
    pub fn new(queue: Arc<Queue>, profile_id: &str, printer: &str) -> Self {
        let notify = queue.notify_for(profile_id);
        Self {
            queue,
            profile_id: profile_id.to_string(),
            printer: printer.to_string(),
            notify,
        }
    }

    /// Run the worker until it is stopped.
    ///
    /// The loop never ends by itself. It waits for work, and when there is none it waits for
    /// the thing that says there is work now.
    pub async fn run(self) {
        loop {
            // There may be work that is already waiting, so the job is taken first and the
            // wait comes after it.
            if let Some(job) = self.queue.claim_next(&self.profile_id) {
                self.run_job(job).await;
                continue;
            }

            // Nothing to do. Wait until somebody says there is work. The timeout is there so
            // that a job that was put in the queue while the server was stopping is not lost.
            tokio::select! {
                _ = self.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(5)) => {}
            }
        }
    }

    /// Print one job and say what happened to it.
    pub async fn run_job(&self, job: Job) {
        let Some(path) = job.spool_path.as_ref().map(std::path::PathBuf::from) else {
            self.queue.finish(
                job.id,
                "failed",
                Some("the document of the job is gone".into()),
                None,
            );
            return;
        };

        // The server is the supervisor: the options that were asked for are corrected against
        // what the printer can really do, and what was really used is what goes back to the
        // client.
        let (applied, notes) = self.queue.supervise(&self.printer, &job.options);
        let mut reason = notes.join("; ");
        if !reason.is_empty() {
            reason.push_str(". ");
        }

        let backend = self.queue.backend().clone();
        let printer = self.printer.clone();
        let result =
            tokio::task::spawn_blocking(move || backend.print(&printer, &path, &applied)).await;

        match result {
            Ok(Ok(print)) => {
                let mut text = print.detail;
                if !notes.is_empty() {
                    text.push_str(&format!(" Changed: {}.", notes.join("; ")));
                }
                self.queue
                    .finish(job.id, "done", Some(text), Some(print.applied));
            }
            Ok(Err(error)) => self.handle_failure(job.id, &error),
            Err(error) => {
                let text = format!("the print could not be run: {error}");
                self.queue.finish(job.id, "failed", Some(text), None);
            }
        }
    }

    /// Say that a print failed, and try again when it is worth trying.
    fn handle_failure(&self, id: i64, error: &PrintError) {
        let text = error.to_string();

        // A printer that is not there or that is offline is worth waiting for, so the job
        // goes back in the queue. A document that is gone is not worth waiting for.
        let worth_trying = matches!(
            error,
            PrintError::UnknownPrinter(_) | PrintError::NotAvailable(_) | PrintError::Timeout(_)
        );

        let attempts = self
            .queue
            .job(id)
            .map(|job| job.attempts)
            .unwrap_or(self.queue.max_attempts);

        if worth_trying && attempts < self.queue.max_attempts {
            // The wait grows with the number of tries, so a printer that is offline for a
            // long time is not asked at full speed.
            let wait = self
                .queue
                .backoff
                .saturating_mul(attempts.max(1))
                .min(std::time::Duration::from_secs(300));
            self.queue.requeue_after(id, &text, wait);
            return;
        }

        self.queue.finish(id, "failed", Some(text), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::fake::FakePrintBackend;
    use crate::db;
    use rusty_proto::options::PrintOptions;

    /// A queue with a database of its own.
    fn queue(name: &str) -> (Arc<Queue>, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("rusty-worker-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");
        let connection = db::open(&dir.join("rusty-printer.db")).expect("the database opens");
        let backend = Arc::new(FakePrintBackend::new(dir.join("printed")));
        let queue = Queue::new(
            Arc::new(std::sync::Mutex::new(connection)),
            backend,
            dir.join("spool"),
        );
        (Arc::new(queue), dir)
    }

    #[tokio::test]
    async fn a_job_is_printed_and_it_is_done() {
        let (queue, dir) = queue("done");
        let (job, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        let claimed = queue.claim_next("p1").expect("a job is taken");

        let worker = Worker::new(queue.clone(), "p1", "Fake Printer");
        worker.run_job(claimed).await;

        let done = queue.job(job.id).expect("the job is there");
        assert_eq!(done.state, "done", "the reason was {:?}", done.reason);
        assert!(
            done.applied.is_some(),
            "the options that were used are kept"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_printer_that_is_not_there_leaves_the_job_in_the_queue() {
        let (queue, dir) = queue("offline");
        let (job, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");
        let claimed = queue.claim_next("p1").expect("a job is taken");

        let worker = Worker::new(queue.clone(), "p1", "no such printer");
        worker.run_job(claimed).await;

        let back = queue.job(job.id).expect("the job is there");
        assert_eq!(back.state, "queued", "the job has to wait for the printer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_job_that_is_given_up_on_is_marked_as_failed() {
        let (queue, dir) = queue("give-up");
        let (job, _) = queue
            .enqueue("p1", "c1", None, None, b"%PDF-1.4", PrintOptions::default())
            .expect("the job goes in");

        // The job is claimed, so the number of tries goes up to one. The worker gives up when
        // the number of tries has reached the maximum.
        for _ in 0..queue.max_attempts {
            // The job waits after every try, so the wait is taken away here, the way the
            // admin does when it retries a job.
            queue.clear_wait(job.id);
            let claimed = queue.claim_next("p1").expect("a job is taken");
            let worker = Worker::new(queue.clone(), "p1", "no such printer");
            worker.run_job(claimed).await;
        }

        let failed = queue.job(job.id).expect("the job is there");
        assert_eq!(failed.state, "failed", "the reason was {:?}", failed.reason);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
