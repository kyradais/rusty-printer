//! The tests of the control API of the client (S10).
//!
//! They start the server of the product on a port of the machine, with HTTPS and its own
//! certificate, and they call the control API of the client, which is the thing the
//! dashboard of the client uses.
//!
//! What they prove:
//! - a server that is scanned is written down, and it is in the list after that,
//! - a server that is scanned a second time is not written down twice,
//! - a server that is not there says what to check, and it is not written down,
//! - the answer of the control API says what is wrong when something is wrong.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::util::ServiceExt;

use rusty_client::config;
use rusty_client::control_api;
use rusty_server::api;
use rusty_server::db;
use rusty_server::server;

/// A number that no other test has, so that two tests never share a folder.
fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// The server of the product, with a profile in it.
struct TestServer {
    /// The address the API listens on.
    address: SocketAddr,
    /// The folder of the test.
    dir: PathBuf,
}

impl TestServer {
    async fn start() -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-ctl-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let mut config = rusty_server::config::Config::with_data_dir(&dir);
        config.listen = SocketAddr::from(([127, 0, 0, 1], 0));

        {
            let db = db::open(&config.database_path()).expect("the database opens");
            db::insert_profile(
                &db,
                &db::Profile {
                    id: "profile-1".to_string(),
                    name: "Kasir".to_string(),
                    windows_printer: "Fake Printer".to_string(),
                    enabled: true,
                    defaults: Default::default(),
                    created_at: api::now(),
                    pin_hash: None,
                },
            )
            .expect("the profile is written");
        }

        let built = server::build(&config).expect("the server is made");
        server::start_workers(&built);
        let address = server::listen(built.clone())
            .await
            .expect("the server listens");

        Self { address, dir }
    }

    /// The address of the server, as it is written by hand.
    fn address(&self) -> String {
        format!("127.0.0.1:{}", self.address.port())
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The control of the client, with its own folder.
struct Control {
    /// The router that is called.
    app: axum::Router,
    /// The file of the configuration.
    config_path: PathBuf,
    /// The folder of the test.
    dir: PathBuf,
}

impl Control {
    fn make() -> Self {
        let dir = std::env::temp_dir().join(format!("rusty-ctl-ui-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let config_path = dir.join("client.toml");
        let installed_path = dir.join("client.json");
        let spool_root = dir.join("spool");

        let state = Arc::new(control_api::ControlState::new(
            config_path.clone(),
            spool_root,
            installed_path,
        ));

        let app = control_api::router(state);
        Self {
            app,
            config_path,
            dir,
        }
    }

    async fn call(&self, request: Request<Body>) -> (StatusCode, String) {
        let answer = self
            .app
            .clone()
            .oneshot(request)
            .await
            .expect("the control answers");
        let status = answer.status();
        let bytes = answer
            .into_body()
            .collect()
            .await
            .expect("the body comes")
            .to_bytes();
        (status, String::from_utf8_lossy(&bytes).to_string())
    }

    async fn post(&self, path: &str, body: &str) -> (StatusCode, String) {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("the request is made");
        self.call(request).await
    }

    async fn get(&self, path: &str) -> (StatusCode, String) {
        let request = Request::builder()
            .uri(path)
            .body(Body::empty())
            .expect("the request is made");
        self.call(request).await
    }

    /// The servers the client knows, read from the file of the configuration.
    fn saved_servers(&self) -> Vec<String> {
        config::load(&self.config_path)
            .unwrap_or_default()
            .servers
            .into_iter()
            .map(|entry| entry.name)
            .collect()
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn a_server_that_is_scanned_is_written_down() {
    let server = TestServer::start().await;
    let control = Control::make();

    let (status, answer) = control
        .post(
            "/control/api/servers/scan",
            &format!(r#"{{"address": "{}"}}"#, server.address()),
        )
        .await;

    assert_eq!(status, StatusCode::OK, "the answer was: {answer}");
    assert!(answer.contains("\"reachable\":true"), "the answer was: {answer}");

    // The server is written down, so it is in the list of the client, and the list is not
    // empty after a refresh.
    let saved = control.saved_servers();
    assert_eq!(saved.len(), 1, "the servers were: {saved:?}");

    let (status, list) = control.get("/control/api/servers").await;
    assert_eq!(status, StatusCode::OK, "the answer was: {list}");
    assert!(list.contains("\"paired\":true"), "the list was: {list}");
}

#[tokio::test]
async fn a_server_that_is_scanned_twice_is_not_written_down_twice() {
    let server = TestServer::start().await;
    let control = Control::make();

    let body = format!(r#"{{"address": "{}"}}"#, server.address());
    let (status, _) = control.post("/control/api/servers/scan", &body).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = control.post("/control/api/servers/scan", &body).await;
    assert_eq!(status, StatusCode::OK);

    let saved = control.saved_servers();
    assert_eq!(saved.len(), 1, "the servers were: {saved:?}");
}

#[tokio::test]
async fn a_server_that_is_not_there_is_not_written_down() {
    let control = Control::make();

    // A port that nothing listens on.
    let (status, answer) = control
        .post(
            "/control/api/servers/scan",
            r#"{"address": "127.0.0.1:47699"}"#,
        )
        .await;

    assert_eq!(status, StatusCode::OK, "the answer was: {answer}");
    assert!(answer.contains("\"reachable\":false"), "the answer was: {answer}");
    // The answer says what to check, so the person knows what to do.
    assert!(answer.contains("rusty-server.exe"), "the answer was: {answer}");

    let saved = control.saved_servers();
    assert!(saved.is_empty(), "the servers were: {saved:?}");
}

#[tokio::test]
async fn a_scan_without_an_address_is_refused() {
    let control = Control::make();

    let (status, answer) = control
        .post("/control/api/servers/scan", r#"{"address": "  "}"#)
        .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "the answer was: {answer}");
}
