//! The tests of the API of the server (S04).
//!
//! They run everywhere, because they do not need the print system and they do not need a
//! network: the router is called directly, with the address of the client written in by hand.
//!
//! What they prove:
//! - a wrong PIN is 401,
//! - the fifth wrong PIN locks the address out,
//! - the right PIN gives a token,
//! - the token can read the profiles,
//! - a token that was taken away does not work any more.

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

use rusty_proto::api::{PairRequest, ProfilesResponse, ServerInfo};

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
    /// The state of the server.
    state: Arc<ServerState>,
    /// The folder of the test.
    dir: std::path::PathBuf,
}

impl TestServer {
    /// Make a server with a PIN.
    fn with_pin(pin: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-api-{}-{}", std::process::id(), unique()));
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

    /// Make a server without a PIN.
    fn without_pin() -> Self {
        let server = Self::with_pin("123456");
        {
            let db = server
                .state
                .db
                .lock()
                .expect("the lock of the database is not poisoned");
            db::delete_setting(&db, auth::PIN_SETTING_KEY).expect("the PIN is taken away");
        }
        server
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

    /// Pair with a PIN.
    async fn pair(&self, pin: &str) -> (StatusCode, String) {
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
        self.call(request).await
    }

    /// Read the profiles with a token.
    async fn profiles(&self, token: &str) -> (StatusCode, String) {
        let request = Request::builder()
            .uri("/api/v1/profiles")
            .header("authorization", format!("Bearer {token}"))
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

#[tokio::test]
async fn the_info_is_open_and_says_that_the_server_is_there() {
    let server = TestServer::with_pin("123456");
    let request = Request::builder()
        .uri("/api/v1/info")
        .body(Body::empty())
        .expect("the request is made");
    let (status, text) = server.call(request).await;

    assert_eq!(status, StatusCode::OK);
    let info: ServerInfo = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(info.server_id, "server-1");
    assert!(info.pairing_enabled, "there is a PIN");
    assert_eq!(info.fingerprint.len(), 64, "a SHA-256 in hex");
}

#[tokio::test]
async fn a_server_without_a_pin_pairs_anybody() {
    // There is no PIN of the server any more (D2): the PIN belongs to the profile, and it
    // is asked for when the profile is installed. So a server without a PIN lets a client
    // pair, and the gate of the profile is the PIN of the profile.
    let server = TestServer::without_pin();
    let request = Request::builder()
        .uri("/api/v1/info")
        .body(Body::empty())
        .expect("the request is made");
    let (status, text) = server.call(request).await;
    assert_eq!(status, StatusCode::OK);
    let info: ServerInfo = serde_json::from_str(&text).expect("the answer is JSON");
    assert!(info.pairing_enabled, "the pairing is always open now");

    let (status, _) = server.pair("").await;
    assert_eq!(status, StatusCode::CREATED, "the pairing goes through");
}

#[tokio::test]
async fn a_wrong_pin_is_401() {
    let server = TestServer::with_pin("123456");
    let (status, _) = server.pair("654321").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_fifth_wrong_pin_locks_the_address_out() {
    let server = TestServer::with_pin("123456");

    for attempt in 1..5 {
        let (status, _) = server.pair("000000").await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "the attempt {attempt} must be a plain refusal"
        );
    }

    let (status, text) = server.pair("000000").await;
    assert_eq!(
        status,
        StatusCode::TOO_MANY_REQUESTS,
        "the fifth wrong PIN must lock the address out: {text}"
    );

    // The right PIN does not help while the address is locked out.
    let (status, _) = server.pair("123456").await;
    assert_eq!(
        status,
        StatusCode::TOO_MANY_REQUESTS,
        "a locked out address must stay locked out"
    );
}

#[tokio::test]
async fn the_right_pin_gives_a_token() {
    let server = TestServer::with_pin("123456");
    let (status, text) = server.pair("123456").await;
    assert_eq!(status, StatusCode::CREATED, "{text}");

    let answer: rusty_proto::api::PairResponse =
        serde_json::from_str(&text).expect("the answer is JSON");
    assert!(!answer.token.is_empty(), "the answer must carry a token");
    assert!(
        !answer.client_id.is_empty(),
        "the answer must carry an identity"
    );
}

#[tokio::test]
async fn the_token_can_read_the_profiles() {
    let server = TestServer::with_pin("123456");

    // The admin makes a profile.
    {
        let db = server
            .state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::insert_profile(
            &db,
            &db::Profile {
                id: "profile-1".to_string(),
                name: "Kasir".to_string(),
                windows_printer: "EPSON L3210 Series".to_string(),
                enabled: true,
                defaults: rusty_proto::options::PrintOptions::default(),
                created_at: api::now(),
                pin_hash: None,
            },
        )
        .expect("the profile is written");
    }

    let (_, text) = server.pair("123456").await;
    let answer: rusty_proto::api::PairResponse =
        serde_json::from_str(&text).expect("the answer is JSON");

    let (status, text) = server.profiles(&answer.token).await;
    assert_eq!(status, StatusCode::OK, "{text}");

    let profiles: ProfilesResponse = serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(profiles.profiles.len(), 1, "there is one profile");
    assert_eq!(profiles.profiles[0].name, "Kasir");
    assert_eq!(profiles.profiles[0].id, "profile-1");
}

#[tokio::test]
async fn a_token_that_was_taken_away_does_not_work() {
    let server = TestServer::with_pin("123456");
    let (_, text) = server.pair("123456").await;
    let answer: rusty_proto::api::PairResponse =
        serde_json::from_str(&text).expect("the answer is JSON");

    let (status, _) = server.profiles(&answer.token).await;
    assert_eq!(status, StatusCode::OK, "the token works to begin with");

    {
        let db = server
            .state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::revoke_client(&db, &answer.client_id).expect("the client is revoked");
    }

    let (status, _) = server.profiles(&answer.token).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "the token of a revoked client must not work"
    );
}

#[tokio::test]
async fn a_request_without_a_token_is_401() {
    let server = TestServer::with_pin("123456");
    let request = Request::builder()
        .uri("/api/v1/profiles")
        .body(Body::empty())
        .expect("the request is made");
    let (status, _) = server.call(request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_token_that_was_never_given_is_401() {
    let server = TestServer::with_pin("123456");
    let (status, _) = server.profiles("this-is-not-a-token").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_disabled_profile_is_shown_with_enabled_false() {
    let server = TestServer::with_pin("123456");
    {
        let db = server
            .state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::insert_profile(
            &db,
            &db::Profile {
                id: "profile-off".to_string(),
                name: "Struk".to_string(),
                windows_printer: "EPSON L360 Series".to_string(),
                enabled: false,
                defaults: rusty_proto::options::PrintOptions::default(),
                created_at: api::now(),
                pin_hash: None,
            },
        )
        .expect("the profile is written");
    }

    let (_, text) = server.pair("123456").await;
    let answer: rusty_proto::api::PairResponse =
        serde_json::from_str(&text).expect("the answer is JSON");
    let (status, text) = server.profiles(&answer.token).await;
    assert_eq!(status, StatusCode::OK);

    // A profile that is turned off is in the list, with `enabled` false, so a client can
    // say that the profile cannot be used instead of saying that it does not exist.
    let profiles: ProfilesResponse = serde_json::from_str(&text).expect("the answer is JSON");
    let off = profiles
        .profiles
        .iter()
        .find(|profile| profile.id == "profile-off")
        .expect("the profile that is turned off is in the list");
    assert!(!off.enabled, "the profile says that it is turned off");
}
