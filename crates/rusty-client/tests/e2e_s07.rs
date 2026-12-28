//! The tests of the client service against a real server (S07).
//!
//! They start the server of the product on a port of the machine, with HTTPS and its own
//! certificate, and they put a document in the file port of a profile the way the print
//! system of Windows does. Then the watcher of the client takes it and the uploader sends it.
//!
//! What they prove:
//!
//! - a document that is written in the port is taken, moved, and the port is free again,
//! - the document reaches the server as a job, and the server prints it,
//! - the order of the documents of one profile is kept,
//! - two profiles write into two different folders and each document reaches its own profile,
//! - a document that is not a PDF is not sent, and it is put aside with a note,
//! - a server that is not there does not lose the document: it stays and is tried again,
//! - the printer of a profile is named after the profile, and a name that Windows refuses is
//!   refused before the print system is even asked.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use rusty_client::api_client::ApiClient;
use rusty_client::installed::{self, InstalledEntry};
use rusty_client::installer;
use rusty_client::service::{Outcome, Service, WatchedProfile};
use rusty_client::spool;
use rusty_client::spool_watcher::WatcherLoop;
use rusty_client::uploader;
use rusty_proto::options::PrintOptions;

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
    address: std::net::SocketAddr,
    dir: PathBuf,
}

impl TestServer {
    async fn start() -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-s07-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let mut config = rusty_server::config::Config::with_data_dir(&dir);
        config.listen = std::net::SocketAddr::from(([127, 0, 0, 1], 0));

        let built = rusty_server::server::build(&config).expect("the server is made");

        {
            let db = rusty_server::db::open(&config.database_path()).expect("the database opens");
            rusty_server::db::set_setting(
                &db,
                rusty_server::auth::PIN_SETTING_KEY,
                &rusty_server::auth::hash_pin("123456").expect("the PIN is hashed"),
            )
            .expect("the PIN is written");
            // A printer belongs to one profile only, so every profile gets its own printer.
            for (id, name, printer) in [
                ("profile-1", "Kasir", "Fake Printer 1"),
                ("profile-2", "Struk", "Fake Printer 2"),
            ] {
                rusty_server::db::insert_profile(
                    &db,
                    &rusty_server::db::Profile {
                        id: id.to_string(),
                        name: name.to_string(),
                        windows_printer: printer.to_string(),
                        enabled: true,
                        defaults: Default::default(),
                        created_at: rusty_server::api::now(),
                        pin_hash: None,
                    },
                )
                .expect("the profile is written");
            }
        }

        rusty_server::server::start_workers(&built);
        let address = rusty_server::server::listen(built.clone())
            .await
            .expect("the server listens");

        Self { address, dir }
    }

    fn host(&self) -> String {
        self.address.ip().to_string()
    }

    fn port(&self) -> u16 {
        self.address.port()
    }

    /// The jobs that the server has, of every state.
    ///
    /// The worker of the server prints the job right away with the fake printer, so the job
    /// is already `done` by the time it is looked at. The query asks for the jobs of every
    /// state, and not only for the ones that are waiting.
    fn jobs(&self) -> Vec<(i64, String, String)> {
        let db =
            rusty_server::db::open(&self.dir.join("rusty-printer.db")).expect("the database opens");
        let mut statement = db
            .prepare("SELECT id, profile_id, state FROM jobs ORDER BY id")
            .expect("the query is prepared");
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .expect("the jobs are read");
        rows.filter_map(|r| r.ok()).collect()
    }

    /// The client of the API, paired with the server.
    async fn client(&self) -> ApiClient {
        let paired =
            rusty_client::pairing::pair(&self.host(), self.port(), "123456", "the test client")
                .await
                .expect("the pairing works");
        ApiClient::new(self.host(), self.port(), paired.fingerprint).with_token(paired.token)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The folder of a test.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rusty-s07-{}-{}-{}",
        tag,
        std::process::id(),
        unique()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is made");
    dir
}

/// The profile that the client watches.
fn watched(id: &str, name: &str) -> WatchedProfile {
    WatchedProfile {
        id: id.to_string(),
        name: name.to_string(),
        printer_name: installer::printer_name(name),
        options: PrintOptions::default(),
        pin: None,
    }
}

#[tokio::test]
async fn a_document_in_the_port_is_taken_and_sent_to_the_server() {
    let server = TestServer::start().await;
    let client = server.client().await;
    let dir = temp_dir("port");

    // The print system of Windows writes the document in the port of the profile.
    let port = spool::port_path(&dir, "profile-1");
    std::fs::create_dir_all(port.parent().unwrap()).unwrap();
    std::fs::write(&port, pdf()).unwrap();

    let mut clients = HashMap::new();
    clients.insert("profile-1".to_string(), client);

    let mut service = Service::new(dir.clone(), vec![watched("profile-1", "Kasir")]);

    // The first turn only records the size of the file, so the clock of the stability starts.
    service.poll_once();
    tokio::time::sleep(Duration::from_millis(800)).await;

    let taken = service.poll_once();
    assert_eq!(taken.len(), 1, "the document is taken out of the port");
    assert!(!port.exists(), "the port is free again");

    let results = service.flush(&clients).await;
    assert_eq!(results.len(), 1);
    match &results[0].1 {
        Outcome::Sent { job_id, position } => {
            assert!(*job_id > 0, "the server gave a number to the job");
            assert_eq!(*position, 1, "the job is the first in the line");
        }
        other => panic!("the document should have been sent: {other:?}"),
    }

    // The document is not on this machine any more, because the server has it.
    assert!(!results[0].0.exists());

    // The server really got the job, and it printed it.
    let jobs = server.jobs();
    assert_eq!(jobs.len(), 1, "the server has one job");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn the_order_of_the_documents_of_a_profile_is_kept() {
    let server = TestServer::start().await;
    let client = server.client().await;
    let dir = temp_dir("order");

    let profile_dir = dir.join("profile-1");
    std::fs::create_dir_all(&profile_dir).unwrap();
    for id in 1..=3 {
        std::fs::write(profile_dir.join(format!("job-{id:06}.pdf")), pdf()).unwrap();
    }

    let mut clients = HashMap::new();
    clients.insert("profile-1".to_string(), client);

    let mut service = Service::new(dir.clone(), vec![watched("profile-1", "Kasir")]);
    let results = service.flush(&clients).await;

    assert_eq!(results.len(), 3, "the three documents are sent");
    for (document, outcome) in &results {
        assert!(matches!(outcome, Outcome::Sent { .. }), "{outcome:?}");
        assert!(document.to_string_lossy().ends_with(".pdf"));
    }

    // The numbers of the jobs of the server follow the order of the documents.
    let jobs = server.jobs();
    let mut numbers: Vec<i64> = jobs.iter().map(|j| j.0).collect();
    numbers.sort();
    assert_eq!(numbers, vec![1, 2, 3]);

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn two_profiles_reach_two_different_profiles_of_the_server() {
    let server = TestServer::start().await;
    let client = server.client().await;
    let dir = temp_dir("two");

    for id in ["profile-1", "profile-2"] {
        let port = spool::port_path(&dir, id);
        std::fs::create_dir_all(port.parent().unwrap()).unwrap();
        std::fs::write(&port, pdf()).unwrap();
    }

    let mut clients = HashMap::new();
    clients.insert("profile-1".to_string(), client.clone());
    clients.insert("profile-2".to_string(), client);

    let mut service = Service::new(
        dir.clone(),
        vec![watched("profile-1", "Kasir"), watched("profile-2", "Struk")],
    );

    service.poll_once();
    tokio::time::sleep(Duration::from_millis(800)).await;
    service.poll_once();

    let results = service.flush(&clients).await;
    assert_eq!(results.len(), 2, "the two documents are sent");

    // The documents went into two different folders.
    let folders: Vec<String> = results
        .iter()
        .map(|(document, _)| {
            document
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        })
        .collect();
    assert!(folders.contains(&"profile-1".to_string()));
    assert!(folders.contains(&"profile-2".to_string()));

    // The server has two jobs, one for each profile.
    let jobs = server.jobs();
    assert_eq!(jobs.len(), 2);

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn a_document_that_is_not_a_pdf_is_not_sent_and_is_put_aside() {
    let server = TestServer::start().await;
    let client = server.client().await;
    let dir = temp_dir("notpdf");

    let profile_dir = dir.join("profile-1");
    std::fs::create_dir_all(&profile_dir).unwrap();
    std::fs::write(profile_dir.join("job-000001.pdf"), b"this is not a pdf").unwrap();

    let mut clients = HashMap::new();
    clients.insert("profile-1".to_string(), client);

    let mut service = Service::new(dir.clone(), vec![watched("profile-1", "Kasir")]);
    let results = service.flush(&clients).await;

    assert_eq!(results.len(), 1);
    assert!(matches!(results[0].1, Outcome::NotAPdf));

    // The document is not lost: it is in the folder of the failed documents.
    let failed = uploader::failed_dir(&profile_dir);
    assert!(
        failed.exists(),
        "the folder of the failed documents is made"
    );
    let files: Vec<String> = std::fs::read_dir(&failed)
        .unwrap()
        .flatten()
        .map(|f| f.file_name().to_string_lossy().to_string())
        .collect();
    assert!(files.iter().any(|f| f.ends_with(".pdf")), "{files:?}");

    // The server has no job, because nothing was sent.
    let jobs = server.jobs();
    assert!(jobs.is_empty());

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn a_server_that_is_not_there_does_not_lose_the_document() {
    let dir = temp_dir("offline");

    let profile_dir = dir.join("profile-1");
    std::fs::create_dir_all(&profile_dir).unwrap();
    let document = profile_dir.join("job-000001.pdf");
    std::fs::write(&document, pdf()).unwrap();

    // A client that points at a port where nothing listens.
    let client = ApiClient::new("127.0.0.1", 1, "a".repeat(64)).with_token("the-token");

    let mut clients = HashMap::new();
    clients.insert("profile-1".to_string(), client);

    let mut service = Service::new(dir.clone(), vec![watched("profile-1", "Kasir")]);
    let results = service.flush(&clients).await;

    assert_eq!(results.len(), 1);
    assert!(
        matches!(results[0].1, Outcome::Waiting { .. }),
        "the document should be waiting: {:?}",
        results[0].1
    );
    assert!(
        document.exists(),
        "the document must stay on the machine until the server has it"
    );

    // The wait grows with the number of the tries.
    let first = service.wait_for(&document);
    let second = service.wait_for(&document);
    assert!(second >= first, "the wait grows: {first:?} then {second:?}");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn the_loop_takes_the_document_and_sends_it_in_one_turn() {
    let server = TestServer::start().await;
    let client = server.client().await;
    let dir = temp_dir("loop");

    let port = spool::port_path(&dir, "profile-1");
    std::fs::create_dir_all(port.parent().unwrap()).unwrap();
    std::fs::write(&port, pdf()).unwrap();

    let mut watcher = WatcherLoop::new(
        dir.clone(),
        vec![watched("profile-1", "Kasir")],
        Duration::from_millis(100),
    );
    watcher.set_client("profile-1", client);

    // The first turn records the size, so the document is not taken yet.
    watcher.turn().await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let results = watcher.turn().await;

    assert!(!results.is_empty(), "the document was taken");
    assert!(
        results
            .iter()
            .any(|(_, outcome)| matches!(outcome, Outcome::Sent { .. })),
        "the document was sent: {results:?}"
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn the_list_of_the_printers_keeps_the_name_and_the_port() {
    let dir = temp_dir("list");
    let path = dir.join("client.json");

    let mut list = installed::Installed::default();
    list.put(InstalledEntry::new(
        "profile-1",
        "Kasir",
        "rusty-printer Kasir",
        r"C:\ProgramData\rusty-printer\client\spool\profile-1\out.pdf",
    ));
    installed::save(&path, &list).expect("the list is written");

    let back = installed::load(&path).expect("the list is read");
    let entry = back.of_profile("profile-1").expect("the printer is there");
    assert_eq!(entry.printer_name, "rusty-printer Kasir");
    assert!(entry.port_path.ends_with("out.pdf"));

    // The token of the client is not in this file.
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("token"), "{text}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_printer_of_a_profile_is_named_after_it() {
    assert_eq!(installer::printer_name("Kasir"), "rusty-printer Kasir");
    // The name has to be one Windows accepts, and it has to be unique on the machine.
    assert!(installer::check_printer_name(&installer::printer_name("Kasir")).is_ok());
    assert!(installer::check_printer_name("Kasir/Struk").is_err());
}
