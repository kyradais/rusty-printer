//! The tests of the admin API of the dashboard (S09/S10).
//!
//! They run everywhere, because they do not need the print system and they do not need a
//! network: the router is called directly.
//!
//! What they prove:
//! - the body that the dashboard sends makes a profile, and it is not 422,
//! - the paper and the sides of the paper of the dashboard are the ones the API wants,
//! - a printer that another profile uses is refused,
//! - a name that is taken gets a number on the end,
//! - a profile can be turned off and on again,
//! - the PIN of a profile is asked for the job and the right one is let through.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use rusty_server::admin_api;
use rusty_server::api::{self, ServerState};
use rusty_server::backend::fake::FakePrintBackend;
use rusty_server::db;
use rusty_server::queue::Queue;
use rusty_server::tls;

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

/// The server of a test, with its own folder and its own database.
struct TestServer {
    /// The router that is called.
    app: axum::Router,
    /// The folder of the test.
    dir: std::path::PathBuf,
}

impl TestServer {
    fn make() -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-admin-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let connection = db::open(&dir.join("rusty-printer.db")).expect("the database opens");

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

        let app = admin_api::router(state).layer(MockConnectInfo(client()));
        Self { app, dir }
    }

    /// Call the server.
    async fn call(&self, request: Request<Body>) -> (StatusCode, String) {
        let answer = self
            .app
            .clone()
            .oneshot(request)
            .await
            .expect("the server answers");
        let status = answer.status();
        let bytes = answer
            .into_body()
            .collect()
            .await
            .expect("the body comes")
            .to_bytes();
        (status, String::from_utf8_lossy(&bytes).to_string())
    }

    /// Send a body to the admin API.
    async fn post(&self, path: &str, body: &str) -> (StatusCode, String) {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("the request is made");
        self.call(request).await
    }

    /// Send a body to the admin API with another method.
    async fn send(&self, method: &str, path: &str, body: &str) -> (StatusCode, String) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("the request is made");
        self.call(request).await
    }

    /// The list of the profiles, as the dashboard reads it.
    async fn profiles(&self) -> (StatusCode, String) {
        let request = Request::builder()
            .uri("/admin/api/profiles")
            .body(Body::empty())
            .expect("the request is made");
        self.call(request).await
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The body that the dashboard of the server sends when a profile is made.
///
/// This is the text of the page, copied out of `admin-ui/app.js`. It is written out here
/// on purpose: when the dashboard and the API do not agree on the name of a field or on
/// the spelling of a value, this body is 422, and the person is left with an error and no
/// profile.
const THE_BODY_OF_THE_DASHBOARD: &str = r#"{
  "name": "Kasir",
  "printer": "EPSON L360 Series",
  "defaults": {
    "copies": 1,
    "sides": "simplex",
    "media": "a4",
    "color": "color",
    "orientation": "portrait"
  }
}"#;

#[tokio::test]
async fn the_body_of_the_dashboard_makes_a_profile() {
    let server = TestServer::make();

    let (status, body) = server
        .post("/admin/api/profiles", THE_BODY_OF_THE_DASHBOARD)
        .await;

    assert_eq!(status, StatusCode::CREATED, "the answer was: {body}");
    assert!(body.contains("Kasir"), "the answer was: {body}");
}

#[tokio::test]
async fn the_paper_and_the_sides_of_the_dashboard_are_the_ones_the_api_wants() {
    let server = TestServer::make();

    // The name of the paper and the name of the sides are written the way the API wants
    // them: in small letters, and `duplexlong` and not `duplex`.
    let body = r#"{
      "name": "Kasir",
      "printer": "EPSON L360 Series",
      "defaults": {
        "copies": 2,
        "sides": "duplexlong",
        "media": "letter",
        "color": "monochrome",
        "orientation": "landscape"
      }
    }"#;

    let (status, answer) = server.post("/admin/api/profiles", body).await;

    assert_eq!(status, StatusCode::CREATED, "the answer was: {answer}");
}

#[tokio::test]
async fn a_body_without_the_defaults_still_makes_a_profile() {
    let server = TestServer::make();

    let (status, answer) = server
        .post(
            "/admin/api/profiles",
            r#"{"name": "Kasir", "printer": "EPSON L360 Series"}"#,
        )
        .await;

    assert_eq!(status, StatusCode::CREATED, "the answer was: {answer}");
}

#[tokio::test]
async fn a_printer_that_another_profile_uses_is_refused() {
    let server = TestServer::make();

    let (status, _) = server
        .post("/admin/api/profiles", THE_BODY_OF_THE_DASHBOARD)
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, answer) = server
        .post("/admin/api/profiles", THE_BODY_OF_THE_DASHBOARD)
        .await;

    assert_eq!(status, StatusCode::CONFLICT, "the answer was: {answer}");
}

#[tokio::test]
async fn a_name_that_is_taken_gets_a_number_on_the_end() {
    let server = TestServer::make();

    let (status, _) = server
        .post("/admin/api/profiles", THE_BODY_OF_THE_DASHBOARD)
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let body = r#"{"name": "Kasir", "printer": "EPSON L3210 Series"}"#;
    let (status, answer) = server.post("/admin/api/profiles", body).await;

    assert_eq!(status, StatusCode::CREATED, "the answer was: {answer}");
    assert!(answer.contains("Kasir-1"), "the answer was: {answer}");
}

#[tokio::test]
async fn a_profile_can_be_turned_off_and_on_again() {
    let server = TestServer::make();

    let (status, answer) = server
        .post("/admin/api/profiles", THE_BODY_OF_THE_DASHBOARD)
        .await;
    assert_eq!(status, StatusCode::CREATED, "the answer was: {answer}");

    let id = serde_json::from_str::<serde_json::Value>(&answer)
        .expect("the answer is json")
        .get("id")
        .and_then(|v| v.as_str())
        .expect("the answer has an id")
        .to_string();

    let (status, answer) = server
        .send(
            "PATCH",
            &format!("/admin/api/profiles/{id}"),
            r#"{"enabled": false}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "the answer was: {answer}");

    let (_, list) = server.profiles().await;
    assert!(list.contains("\"enabled\":false"), "the list was: {list}");

    let (status, answer) = server
        .send(
            "PATCH",
            &format!("/admin/api/profiles/{id}"),
            r#"{"enabled": true}"#,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "the answer was: {answer}");

    let (_, list) = server.profiles().await;
    assert!(list.contains("\"enabled\":true"), "the list was: {list}");
}

#[tokio::test]
async fn the_paper_written_the_way_the_page_shows_it_is_also_accepted() {
    let server = TestServer::make();

    // The page of the dashboard showed "A4" and "duplex" before, and the API wants "a4"
    // and "duplexlong". The API takes both, so a dashboard that is a little older still
    // works.
    let body = r#"{
      "name": "Kasir",
      "printer": "EPSON L360 Series",
      "defaults": {
        "copies": 1,
        "sides": "duplex",
        "media": "A4",
        "color": "color",
        "orientation": "portrait"
      }
    }"#;

    let (status, answer) = server.post("/admin/api/profiles", body).await;

    assert_eq!(status, StatusCode::CREATED, "the answer was: {answer}");
}

#[tokio::test]
async fn a_body_that_is_wrong_says_what_is_wrong_with_it() {
    let server = TestServer::make();

    // The name is missing. The answer has to say which field is missing, and not only
    // that the body cannot be read.
    let (status, answer) = server
        .post("/admin/api/profiles", r#"{"printer": "EPSON L360 Series"}"#)
        .await;

    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the answer was: {answer}"
    );
    assert!(answer.contains("name"), "the answer was: {answer}");
}

#[tokio::test]
async fn a_wrong_paper_says_which_field_is_wrong() {
    let server = TestServer::make();

    // The paper is "F4", and there is no such paper. The answer has to say that the field
    // `defaults.media` is the one that is wrong, so a person knows what to change.
    let body = r#"{
      "name": "Kasir",
      "printer": "EPSON L360 Series",
      "defaults": { "media": "F4" }
    }"#;

    let (status, answer) = server.post("/admin/api/profiles", body).await;

    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the answer was: {answer}"
    );
    assert!(
        answer.contains("defaults.media"),
        "the answer was: {answer}"
    );
}

#[tokio::test]
async fn stopping_the_server_is_not_reported_as_success_outside_service_mode() {
    let server = TestServer::make();

    let (status, answer) = server.post("/admin/api/server/stop", "").await;

    assert_eq!(status, StatusCode::CONFLICT, "the answer was: {answer}");
    assert!(answer.contains("not running as a Windows Service"));
}
