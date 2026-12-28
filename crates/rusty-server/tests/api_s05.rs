//! The tests of the queue and of the jobs of the API (S05).
//!
//! They run everywhere, because they do not need the print system and they do not need a
//! network: the router is called directly, with the address of the client written in by hand,
//! and the fake backend writes the document into a folder instead of printing it.
//!
//! What they prove:
//! - a job that is sent is accepted and gets a place in the line,
//! - the options travel in the `X-Options` header and the server answers what it will use,
//! - a body that is not a PDF is refused,
//! - the jobs of a profile are printed in the order they came in,
//! - the jobs of two profiles are printed at the same time,
//! - a job that was being printed goes back in the queue after a restart,
//! - a waiting job can be cancelled,
//! - a client cannot read or cancel the job of another client.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use rusty_server::api::{self, ServerState};
use rusty_server::auth;
use rusty_server::backend::fake::FakePrintBackend;
use rusty_server::db;
use rusty_server::queue::Queue;
use rusty_server::tls;
use rusty_server::worker::Worker;

use rusty_proto::api::{JobAccepted, JobStatus, PairRequest, PairResponse};
use rusty_proto::options::{PrintMedia, PrintOptions, PrintSides};

/// A number that no other test has, so that two tests never share a folder.
fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// The address of the client in the tests.
fn client() -> SocketAddr {
    SocketAddr::from(([10, 0, 0, 7], 51234))
}

/// A PDF that is small but real enough for the tests.
fn pdf() -> Vec<u8> {
    b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n".to_vec()
}

/// The server of a test, with its own folder and its own database.
struct TestServer {
    /// The router that is called.
    app: axum::Router,
    /// The state of the server.
    state: Arc<ServerState>,
    /// The folder of the test.
    dir: std::path::PathBuf,
}

impl TestServer {
    /// Make a server with a PIN.
    fn with_pin(pin: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-s05-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let connection = db::open(&dir.join("rusty-printer.db")).expect("the database opens");
        db::set_setting(
            &connection,
            auth::PIN_SETTING_KEY,
            &auth::hash_pin(pin).expect("the PIN is hashed"),
        )
        .expect("the hash is written");

        let material = tls::generate("TEST-SERVER", &[]).expect("the certificate is made");

        let shared = Arc::new(std::sync::Mutex::new(connection));
        let queue = Arc::new(Queue::new(
            shared.clone(),
            Arc::new(FakePrintBackend::new(dir.join("printed"))),
            dir.join("spool"),
        ));

        let state = Arc::new(ServerState::new(
            shared,
            "server-1".to_string(),
            "the test server".to_string(),
            api::VERSION.to_string(),
            material,
            api::Limits::default(),
            queue,
            47631,
        ));

        let app = api::router(state.clone()).layer(MockConnectInfo(client()));
        Self { app, state, dir }
    }

    /// Call the server.
    async fn call(&self, request: Request<Body>) -> (StatusCode, String, axum::http::HeaderMap) {
        let answer = self
            .app
            .clone()
            .oneshot(request)
            .await
            .expect("the server answers");
        let status = answer.status();
        let headers = answer.headers().clone();
        let bytes = answer
            .into_body()
            .collect()
            .await
            .expect("the body comes")
            .to_bytes();
        (status, String::from_utf8_lossy(&bytes).to_string(), headers)
    }

    /// Pair with a PIN and give back the token.
    async fn pair(&self, pin: &str) -> String {
        let body = serde_json::to_string(&PairRequest {
            pin: pin.to_string(),
            client_name: "the test client".to_string(),
        })
        .expect("the request serialises");
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/pair")
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("the request is made");
        let (status, text, _) = self.call(request).await;
        assert_eq!(status, StatusCode::CREATED, "{text}");
        let answer: PairResponse = serde_json::from_str(&text).expect("the answer is JSON");
        answer.token
    }

    /// Send a job to a profile.
    async fn submit(
        &self,
        token: &str,
        profile_id: &str,
        document: &[u8],
        options: Option<&str>,
    ) -> (StatusCode, String, axum::http::HeaderMap) {
        let mut builder = Request::builder()
            .method("POST")
            .uri(format!("/api/v1/profiles/{profile_id}/jobs"))
            .header("authorization", format!("Bearer {token}"))
            .header("x-doc-name", "struk.pdf")
            .header("x-doc-format", "application/pdf");
        if let Some(options) = options {
            builder = builder.header("x-options", options);
        }
        let request = builder
            .body(Body::from(document.to_vec()))
            .expect("the request is made");
        self.call(request).await
    }

    /// Read a job.
    async fn job(&self, token: &str, job_id: i64) -> (StatusCode, String) {
        let request = Request::builder()
            .uri(format!("/api/v1/jobs/{job_id}"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .expect("the request is made");
        let (status, text, _) = self.call(request).await;
        (status, text)
    }

    /// Cancel a job.
    async fn cancel(&self, token: &str, job_id: i64) -> (StatusCode, String) {
        let request = Request::builder()
            .method("DELETE")
            .uri(format!("/api/v1/jobs/{job_id}"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .expect("the request is made");
        let (status, text, _) = self.call(request).await;
        (status, text)
    }

    /// Make a profile.
    fn add_profile(&self, id: &str, name: &str, printer: &str) {
        let db = self
            .state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::insert_profile(
            &db,
            &db::Profile {
                id: id.to_string(),
                name: name.to_string(),
                windows_printer: printer.to_string(),
                enabled: true,
                defaults: PrintOptions::default(),
                created_at: api::now(),
                pin_hash: None,
            },
        )
        .expect("the profile is written");
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn a_job_is_accepted_and_it_gets_a_place_in_the_line() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let (status, text, _) = server.submit(&token, "profile-1", &pdf(), None).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{text}");

    let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(answer.position, 1, "the first job is first in the line");
    assert!(answer.job_id > 0, "the job has a number");
}

#[tokio::test]
async fn the_options_travel_in_the_header_and_the_server_says_what_it_will_use() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let options = r#"{"copies":3,"sides":"duplexlong","media":"a4","orientation":"landscape"}"#;
    let (status, text, headers) = server
        .submit(&token, "profile-1", &pdf(), Some(options))
        .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{text}");

    // The server is the supervisor, so it says what it will really use.
    let applied = headers
        .get("x-applied-options")
        .expect("the header X-Applied-Options has to be there")
        .to_str()
        .expect("the header is text");
    let parsed: PrintOptions = serde_json::from_str(applied).expect("the header is JSON");
    assert_eq!(parsed.copies, 3);
    assert_eq!(parsed.sides, PrintSides::DuplexLong);
    assert_eq!(parsed.media, PrintMedia::A4);
}

#[tokio::test]
async fn a_body_that_is_not_a_pdf_is_refused() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let (status, _, _) = server
        .submit(&token, "profile-1", b"this is not a PDF", None)
        .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn an_option_that_is_not_known_is_an_error() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let (status, _, _) = server
        .submit(&token, "profile-1", &pdf(), Some(r#"{"colour":"pink"}"#))
        .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "an option that is not known must be an error, not something to ignore"
    );
}

#[tokio::test]
async fn a_job_to_a_profile_that_is_not_there_is_404() {
    let server = TestServer::with_pin("123456");
    let token = server.pair("123456").await;

    let (status, _, _) = server.submit(&token, "no-such-profile", &pdf(), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_job_without_a_token_is_401() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");

    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/profiles/profile-1/jobs")
        .body(Body::from(pdf()))
        .expect("the request is made");
    let (status, _, _) = server.call(request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_jobs_of_a_profile_are_printed_in_the_order_they_came_in() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let mut ids = Vec::new();
    for _ in 0..3 {
        let (status, text, _) = server.submit(&token, "profile-1", &pdf(), None).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{text}");
        let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");
        ids.push(answer.job_id);
    }
    assert!(ids[0] < ids[1], "the numbers go up");
    assert!(ids[1] < ids[2], "the numbers go up");

    // The worker takes them one at a time, in the order of their numbers.
    let queue = server.state.queue.clone();
    let mut taken = Vec::new();
    while let Some(job) = queue.claim_next("profile-1") {
        taken.push(job.id);
    }
    assert_eq!(
        taken, ids,
        "the jobs have to be printed in the order they came in"
    );
}

#[tokio::test]
async fn the_jobs_of_two_profiles_are_printed_at_the_same_time() {
    let server = TestServer::with_pin("123456");
    // A printer belongs to one profile only, so the two profiles get their own printers.
    server.add_profile("profile-1", "Kasir", "Fake Printer 1");
    server.add_profile("profile-2", "Struk", "Fake Printer 2");
    let token = server.pair("123456").await;

    server.submit(&token, "profile-1", &pdf(), None).await;
    server.submit(&token, "profile-2", &pdf(), None).await;

    // Each profile has its own line, so one waiting job does not stop the other.
    let queue = server.state.queue.clone();
    assert!(queue.claim_next("profile-1").is_some());
    assert!(
        queue.claim_next("profile-2").is_some(),
        "the second profile must not wait for the first one"
    );
}

#[tokio::test]
async fn a_waiting_job_can_be_cancelled() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let (_, text, _) = server.submit(&token, "profile-1", &pdf(), None).await;
    let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");

    let (status, text) = server.cancel(&token, answer.job_id).await;
    assert_eq!(status, StatusCode::OK, "{text}");

    let (status, text) = server.job(&token, answer.job_id).await;
    assert_eq!(status, StatusCode::OK);
    let status: JobStatus = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(status.state, "canceled");
}

#[tokio::test]
async fn a_client_cannot_read_or_cancel_the_job_of_another_client() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let first = server.pair("123456").await;
    let second = server.pair("123456").await;

    let (_, text, _) = server.submit(&first, "profile-1", &pdf(), None).await;
    let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");

    let (status, _) = server.job(&second, answer.job_id).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the job is not of this client"
    );

    let (status, _) = server.cancel(&second, answer.job_id).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the job is not of this client"
    );
}

#[tokio::test]
async fn a_job_that_was_being_printed_goes_back_in_the_queue_after_a_restart() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let (_, text, _) = server.submit(&token, "profile-1", &pdf(), None).await;
    let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");

    // The job is taken, so the server thinks it is being printed, and then the server stops.
    let queue = server.state.queue.clone();
    queue.claim_next("profile-1").expect("a job is taken");

    // The server starts again.
    assert_eq!(queue.recover(), 1, "the job has to go back in the queue");

    let (status, text) = server.job(&token, answer.job_id).await;
    assert_eq!(status, StatusCode::OK);
    let status: JobStatus = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(status.state, "queued", "nothing may be lost");
}

#[tokio::test]
async fn the_worker_prints_the_job_and_says_that_it_is_done() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "Fake Printer");
    let token = server.pair("123456").await;

    let (_, text, _) = server.submit(&token, "profile-1", &pdf(), None).await;
    let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");

    let queue = server.state.queue.clone();
    let claimed = queue.claim_next("profile-1").expect("a job is taken");
    let worker = Worker::new(queue.clone(), "profile-1", "Fake Printer");
    worker.run_job(claimed).await;

    let (status, text) = server.job(&token, answer.job_id).await;
    assert_eq!(status, StatusCode::OK);
    let status: JobStatus = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(status.state, "done", "the reason was {:?}", status.reason);
    assert!(
        status.applied.is_some(),
        "the settings that were really used have to be there"
    );

    // The document really arrived at the backend.
    let printed = server.dir.join("printed");
    let count = std::fs::read_dir(&printed)
        .expect("the folder is there")
        .filter_map(|e| e.ok())
        .count();
    assert_eq!(count, 1, "the document has to be printed");
}

#[tokio::test]
async fn a_job_that_failed_waits_before_it_is_tried_again() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "no such printer");
    let token = server.pair("123456").await;

    server.submit(&token, "profile-1", &pdf(), None).await;

    let queue = server.state.queue.clone();
    let claimed = queue.claim_next("profile-1").expect("a job is taken");
    let worker = Worker::new(queue.clone(), "profile-1", "no such printer");
    worker.run_job(claimed).await;

    // The job is waiting again, but not right away: the worker must not spin on a printer
    // that is not there.
    let job = queue.job(1).expect("the job is there");
    assert_eq!(job.state, "queued");
    assert!(
        job.not_before > api::now_seconds(),
        "the job has to wait before it is tried again, not_before was {}",
        job.not_before
    );
    assert!(
        queue.claim_next("profile-1").is_none(),
        "the job may not be taken while it is waiting"
    );
}

#[tokio::test]
async fn a_printer_that_is_not_there_leaves_the_job_waiting() {
    let server = TestServer::with_pin("123456");
    server.add_profile("profile-1", "Kasir", "no such printer");
    let token = server.pair("123456").await;

    let (_, text, _) = server.submit(&token, "profile-1", &pdf(), None).await;
    let answer: JobAccepted = serde_json::from_str(&text).expect("the answer is JSON");

    let queue = server.state.queue.clone();
    let claimed = queue.claim_next("profile-1").expect("a job is taken");
    let worker = Worker::new(queue.clone(), "profile-1", "no such printer");
    worker.run_job(claimed).await;

    let (status, text) = server.job(&token, answer.job_id).await;
    assert_eq!(status, StatusCode::OK);
    let status: JobStatus = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(
        status.state, "queued",
        "a printer that is not there must not lose the job"
    );
}
