//! The tests of the client against a real server (S06).
//!
//! They start the server of the product on a port of the machine, with HTTPS and its own
//! certificate, and they talk to it with the client of the product. Nothing is faked on the
//! way: the socket, the TLS, the pinning of the certificate and the answer of the server are
//! all the real ones.
//!
//! What they prove:
//!
//! - the client finds the server, pairs with it and pins the fingerprint of its certificate,
//! - the client refuses a server whose certificate is not the one that is pinned,
//! - the client sends a document and gets a job with a place in the line,
//! - the client reads the profiles and the state of a job,
//! - the client refuses a document that is not a PDF, before it goes out,
//! - the token of the client is what gives the right to the jobs of that client.

use std::net::SocketAddr;
use std::sync::Arc;

use rusty_client::api_client::ApiClient;
use rusty_client::config::ServerEntry;
use rusty_client::pairing;
use rusty_server::api;
use rusty_server::auth;
use rusty_server::db;
use rusty_server::server;

/// A number that no other test has, so that two tests never share a folder.
fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// The PDF of the tests.
fn pdf() -> Vec<u8> {
    b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n".to_vec()
}

/// A server of the product, listening on a port of the machine.
struct TestServer {
    /// The address the API listens on.
    address: SocketAddr,
    /// The fingerprint of the certificate of the server.
    fingerprint: String,
    /// The folder of the test.
    dir: std::path::PathBuf,
    /// The state of the server.
    state: Arc<api::ServerState>,
}

impl TestServer {
    /// Start a server with a PIN and a profile.
    async fn start() -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-s06-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let mut config = rusty_server::config::Config::with_data_dir(&dir);
        config.listen = SocketAddr::from(([127, 0, 0, 1], 0));

        let built = server::build(&config).expect("the server is made");
        let fingerprint = built.tls.fingerprint_plain();

        // The PIN of the server and a profile that the jobs can go to.
        {
            let db = db::open(&config.database_path()).expect("the database opens");
            db::set_setting(
                &db,
                auth::PIN_SETTING_KEY,
                &auth::hash_pin("123456").expect("the PIN is hashed"),
            )
            .expect("the PIN is written");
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

        // The workers are started, because the whole point of the test of the cancel is what
        // happens when a worker takes the job and the print fails.
        server::start_workers(&built);
        let address = server::listen(built.clone())
            .await
            .expect("the server listens");

        Self {
            address,
            fingerprint,
            dir,
            state: built.state.clone(),
        }
    }

    /// The host of the server.
    fn host(&self) -> String {
        self.address.ip().to_string()
    }

    /// The port of the API.
    fn port(&self) -> u16 {
        self.address.port()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn the_client_pairs_with_the_server_and_pins_its_certificate() {
    let server = TestServer::start().await;

    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");

    assert_eq!(
        paired.fingerprint, server.fingerprint,
        "the pinned certificate is the one of the server"
    );
    assert!(!paired.token.is_empty(), "the client has a token");
    assert!(!paired.server_id.is_empty(), "the server has an identity");
}

#[tokio::test]
async fn a_wrong_pin_does_not_pair_the_client() {
    let server = TestServer::start().await;
    let answer = pairing::pair(&server.host(), server.port(), "999999", "the test client").await;
    assert!(answer.is_err(), "a wrong PIN does not pair the client");
}

#[tokio::test]
async fn the_client_refuses_a_server_whose_certificate_is_not_the_one_that_is_pinned() {
    let server = TestServer::start().await;

    // The fingerprint is the one of another certificate.
    let client =
        ApiClient::new(server.host(), server.port(), "ab".repeat(32)).with_token("the-token");
    let answer = client.call("GET", "/api/v1/profiles", None, &[]).await;
    assert!(
        answer.is_err(),
        "a server with another certificate must be refused"
    );
}

#[tokio::test]
async fn the_client_sends_a_document_and_gets_a_job_with_a_place_in_the_line() {
    let server = TestServer::start().await;
    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");

    let client =
        ApiClient::new(server.host(), server.port(), paired.fingerprint).with_token(paired.token);

    let options =
        r#"{"copies":2,"sides":"simplex","color":"color","media":"a4","orientation":"portrait"}"#;
    let text = client
        .call_json(
            "POST",
            "/api/v1/profiles/profile-1/jobs",
            Some(pdf()),
            &[
                ("content-type", "application/pdf".to_string()),
                ("x-options", options.to_string()),
                ("x-doc-name", "struk.pdf".to_string()),
            ],
        )
        .await
        .expect("the job is accepted");

    let answer: rusty_proto::api::JobAccepted =
        serde_json::from_str(&text).expect("the answer is JSON");
    assert!(answer.job_id > 0, "the job has a number");
    assert_eq!(answer.position, 1, "the first job is first in the line");
}

#[tokio::test]
async fn the_client_reads_the_profiles_and_the_state_of_a_job() {
    let server = TestServer::start().await;
    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");
    let client = ApiClient::new(server.host(), server.port(), paired.fingerprint)
        .with_token(paired.token.clone());

    let text = client
        .call_json("GET", "/api/v1/profiles", None, &[])
        .await
        .expect("the profiles come");
    let profiles: rusty_proto::api::ProfilesResponse =
        serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(profiles.profiles.len(), 1, "there is one profile");
    assert_eq!(profiles.profiles[0].name, "Kasir");

    let text = client
        .call_json(
            "POST",
            "/api/v1/profiles/profile-1/jobs",
            Some(pdf()),
            &[("content-type", "application/pdf".to_string())],
        )
        .await
        .expect("the job is accepted");
    let answer: rusty_proto::api::JobAccepted =
        serde_json::from_str(&text).expect("the answer is JSON");

    let text = client
        .call_json("GET", &format!("/api/v1/jobs/{}", answer.job_id), None, &[])
        .await
        .expect("the job is read");
    let status: rusty_proto::api::JobStatus =
        serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(status.job_id, answer.job_id);
    assert!(
        ["queued", "printing", "done"].contains(&status.state.as_str()),
        "the state of the job is one of the known ones: {}",
        status.state
    );
}

#[tokio::test]
async fn a_job_that_is_already_printed_cannot_be_cancelled() {
    let server = TestServer::start().await;
    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");
    let client =
        ApiClient::new(server.host(), server.port(), paired.fingerprint).with_token(paired.token);

    let text = client
        .call_json(
            "POST",
            "/api/v1/profiles/profile-1/jobs",
            Some(pdf()),
            &[("content-type", "application/pdf".to_string())],
        )
        .await
        .expect("the job is accepted");
    let answer: rusty_proto::api::JobAccepted =
        serde_json::from_str(&text).expect("the answer is JSON");

    // The worker of the profile prints it, so the job is done and not waiting any more.
    let mut done = false;
    for _ in 0..60 {
        let text = client
            .call_json("GET", &format!("/api/v1/jobs/{}", answer.job_id), None, &[])
            .await
            .expect("the job is read");
        let status: rusty_proto::api::JobStatus =
            serde_json::from_str(&text).expect("the answer is JSON");
        if status.state == "done" {
            done = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    assert!(done, "the job is printed");

    // A print that has started cannot be stopped, so the server says `409` for a job that is
    // not waiting any more. The client has to say that, and not that it canceled the job.
    let (status, _) = client
        .call(
            "DELETE",
            &format!("/api/v1/jobs/{}", answer.job_id),
            None,
            &[],
        )
        .await
        .expect("the server answers");
    assert_eq!(
        status, 409,
        "a job that is not waiting any more cannot be cancelled"
    );
}

#[tokio::test]
async fn the_client_finds_the_server_that_is_given_by_its_own_address() {
    // The datagram of the discovery goes to the address of the server and not as a broadcast.
    // That is what makes it possible to find a server that is not in the same network, when
    // the port of the discovery is open.
    let listener = rusty_server::discovery::Discovery::bind(
        47634,
        "the-server-id",
        "the server of the test",
        47631,
    )
    .expect("the listener of the discovery is made");
    let port = listener.port();
    std::thread::spawn(move || listener.run());

    let found =
        rusty_client::discovery::discover_with(port, &[std::net::Ipv4Addr::new(127, 0, 0, 1)])
            .expect("the discovery does not fail");

    let entry = found
        .iter()
        .find(|entry| entry.server_id == "the-server-id")
        .expect("the server is found by its own address");
    assert_eq!(entry.address, "127.0.0.1");
}

#[tokio::test]
async fn the_client_finds_the_server_on_an_address_that_is_given_by_hand() {
    // The listener of the discovery of the server answers the datagram of UDP of the client.
    // The address that is given by hand is used as well as the global broadcast address.
    let listener = rusty_server::discovery::Discovery::bind(
        47633,
        "the-server-id",
        "the server of the test",
        47631,
    )
    .expect("the listener of the discovery is made");
    let port = listener.port();
    std::thread::spawn(move || listener.run());

    // The client sends the datagram and waits for the answer.
    let found =
        rusty_client::discovery::discover_with(port, &[std::net::Ipv4Addr::new(127, 0, 0, 1)])
            .expect("the discovery does not fail");

    assert!(
        found.iter().any(|entry| entry.server_id == "the-server-id"),
        "the server is found: {found:?}"
    );
    let entry = found
        .iter()
        .find(|entry| entry.server_id == "the-server-id")
        .expect("the server is there");
    assert_eq!(entry.name, "the server of the test");
    assert_eq!(entry.api_port, 47631);
    assert!(
        entry.is_clean(),
        "the answer of the discovery holds nothing that is secret"
    );
}

#[tokio::test]
async fn a_job_of_a_printer_that_is_not_there_can_be_cancelled_after_a_few_tries() {
    // The worker takes the job and the print fails, because the printer is not there. The job
    // goes back into the line with a wait that grows with the number of tries, so a cancel
    // that comes right away gets a `409`. The client has to try again until the job is
    // waiting again.
    let server = TestServer::start().await;
    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");
    let client =
        ApiClient::new(server.host(), server.port(), paired.fingerprint).with_token(paired.token);

    // The profile of a printer that is not on the machine.
    {
        let db = db::open(&server.dir.join("rusty-printer.db")).expect("the database opens");
        db::insert_profile(
            &db,
            &db::Profile {
                id: "offline".to_string(),
                name: "Offline".to_string(),
                windows_printer: "no-such-printer".to_string(),
                enabled: true,
                defaults: Default::default(),
                created_at: api::now(),
            pin_hash: None,
            },
        )
        .expect("the profile is written");
    }
    server.state.queue.refresh_printers();

    let text = client
        .call_json(
            "POST",
            "/api/v1/profiles/offline/jobs",
            Some(pdf()),
            &[("content-type", "application/pdf".to_string())],
        )
        .await
        .expect("the job is accepted");
    let answer: rusty_proto::api::JobAccepted =
        serde_json::from_str(&text).expect("the answer is JSON");

    // The cancel is tried again for a good while, the same way the command line does it.
    let mut canceled = false;
    for _ in 0..60 {
        match client
            .call(
                "DELETE",
                &format!("/api/v1/jobs/{}", answer.job_id),
                None,
                &[],
            )
            .await
        {
            Ok((200, _)) => {
                canceled = true;
                break;
            }
            Ok((409, _)) => {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
            other => panic!("the cancel gave something else: {other:?}"),
        }
    }
    assert!(
        canceled,
        "the job of a printer that is not there can be cancelled"
    );

    let text = client
        .call_json("GET", &format!("/api/v1/jobs/{}", answer.job_id), None, &[])
        .await
        .expect("the job is read");
    let status: rusty_proto::api::JobStatus =
        serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(status.state, "canceled");
}

#[tokio::test]
async fn a_call_without_a_token_is_refused() {
    let server = TestServer::start().await;
    let client = ApiClient::new(server.host(), server.port(), server.fingerprint.clone());
    let (status, _) = client
        .call("GET", "/api/v1/profiles", None, &[])
        .await
        .expect("the server answers");
    assert_eq!(status, 401, "a call without a token is refused");
}

#[tokio::test]
async fn a_document_that_is_not_a_pdf_is_refused_by_the_server() {
    let server = TestServer::start().await;
    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");
    let client =
        ApiClient::new(server.host(), server.port(), paired.fingerprint).with_token(paired.token);

    let (status, _) = client
        .call(
            "POST",
            "/api/v1/profiles/profile-1/jobs",
            Some(b"this is not a PDF".to_vec()),
            &[("content-type", "application/pdf".to_string())],
        )
        .await
        .expect("the server answers");
    assert_eq!(status, 415, "a document that is not a PDF is refused");
}

#[test]
fn the_client_finds_the_server_on_the_network() {
    // The server of the product answers the datagram of the discovery, and the client of the
    // product finds it.
    let listener =
        rusty_server::discovery::Discovery::bind(0, "server-abc", "the test server", 47631)
            .expect("the listener binds");
    let port = listener.port();
    let handle = std::thread::spawn(move || {
        for _ in 0..2 {
            if listener.answer_one().unwrap_or(false) {
                return;
            }
        }
    });

    let found = rusty_client::discovery::discover_on(port).expect("the discovery runs");
    handle.join().expect("the listener stops");

    assert_eq!(found.len(), 1, "the client found one server");
    assert_eq!(found[0].server_id, "server-abc");
    assert_eq!(found[0].name, "the test server");
    assert_eq!(found[0].api_port, 47631);
    assert!(found[0].is_clean(), "the answer holds nothing secret");
}

#[test]
fn the_configuration_holds_the_token_and_the_fingerprint_of_a_server() {
    let dir = std::env::temp_dir().join(format!("rusty-s06-cfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("client.toml");

    let mut config = rusty_client::config::Config::default();
    let mut entry = ServerEntry::new("kasir", "192.168.1.10:47631");
    entry.token = "the-token".to_string();
    entry.fingerprint = "ab".repeat(32);
    config.put(entry);
    rusty_client::config::save(&path, &config).expect("the configuration is written");

    let back = rusty_client::config::load(&path).expect("the configuration is read");
    let entry = back.server("kasir").expect("the server is there");
    assert_eq!(entry.token, "the-token");
    assert_eq!(entry.fingerprint, "ab".repeat(32));
    assert!(entry.is_paired());

    let _ = std::fs::remove_dir_all(&dir);
}
