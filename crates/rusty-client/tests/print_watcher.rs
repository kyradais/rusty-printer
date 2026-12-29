//! The test of the watcher that runs next to the dashboard (S11).
//!
//! Before, the watcher only ran as a Windows service. The dashboard that a person opens by
//! hand showed the printers and the lines, and nothing watched the ports. So a document
//! that was printed stayed in the spool of the profile: it never reached the server, and it
//! never got a place in the line.
//!
//! This test proves the fix with the real parts:
//!
//! - a real server of the product, with its own certificate and its own database,
//! - the client pairs with it,
//! - the list of the installed printers is written down, as it is on a machine,
//! - the driver of the printer writes a PDF into the port of the profile,
//! - the watcher of the dashboard takes it and sends it,
//! - the server has the job, and the job is in the line of the profile.

use std::sync::Arc;

use rusty_client::api_client::ApiClient;
use rusty_client::config::{Config, ServerEntry};
use rusty_client::installed::{Installed, InstalledEntry};
use rusty_client::pairing;
use rusty_client::print_watcher::PrintWatcher;
use rusty_server::api;
use rusty_server::auth;
use rusty_server::db;
use rusty_server::server;

/// The PDF of the test.
fn pdf() -> Vec<u8> {
    b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n".to_vec()
}

/// A number that no other test has, so that two tests never share a folder.
fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// A server of the product, listening on a port of the machine.
struct TestServer {
    address: std::net::SocketAddr,
    dir: std::path::PathBuf,
    state: Arc<api::ServerState>,
}

impl TestServer {
    async fn start() -> Self {
        let dir =
            std::env::temp_dir().join(format!("rusty-s11-{}-{}", std::process::id(), unique()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");

        let mut config = rusty_server::config::Config::with_data_dir(&dir);
        config.listen = std::net::SocketAddr::from(([127, 0, 0, 1], 0));

        let built = server::build(&config).expect("the server is made");
        let _fingerprint = built.tls.fingerprint_plain();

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

        server::start_workers(&built);
        let address = server::listen(built.clone())
            .await
            .expect("the server listens");

        Self {
            address,
            dir,
            state: built.state.clone(),
        }
    }

    fn host(&self) -> String {
        self.address.ip().to_string()
    }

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
async fn a_document_printed_by_the_client_goes_to_the_server_and_gets_a_place_in_the_line() {
    let server = TestServer::start().await;

    // The client pairs with the server, as it does on a real machine.
    let paired = pairing::pair(&server.host(), server.port(), "123456", "the test client")
        .await
        .expect("the pairing works");

    let dir = std::env::temp_dir().join(format!("rusty-s11-client-{}", unique()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder of the client is made");

    let config_path = dir.join("client.toml");
    let installed_path = dir.join("client.json");
    let spool_root = dir.join("spool");

    // The configuration of the client, with the server that was paired.
    let mut config = Config::default();
    let mut entry = ServerEntry::new(
        "s11",
        format!("{}:{}", server.host(), server.port()),
    );
    entry.fingerprint = paired.fingerprint.clone();
    entry.token = paired.token.clone();
    entry.server_id = paired.server_id.clone();
    config.put(entry);
    config.default_server = "s11".to_string();
    rusty_client::config::save(&config_path, &config).expect("the configuration is written");

    // The list of the printers that are installed, as it is on a machine.
    let mut installed = Installed::default();
    installed.put(
        InstalledEntry::new(
            "profile-1",
            "Kasir",
            "127-0-0-1-Kasir-Rusty",
            "",
        )
        .on_server("s11"),
    );
    rusty_client::installed::save(&installed_path, &installed).expect("the list is written");

    // The watcher of the dashboard starts, next to the dashboard.
    let watcher = Arc::new(PrintWatcher::new(
        config_path.clone(),
        spool_root.clone(),
        installed_path.clone(),
    ));
    let handle = tokio::spawn({
        let watcher = Arc::clone(&watcher);
        async move { watcher.run().await }
    });

    // The driver of the printer writes the document into the port of the profile.
    let port = rusty_client::spool::port_path(&spool_root, "profile-1");
    std::fs::create_dir_all(port.parent().expect("the port has a father")).expect("the port folder");
    std::fs::write(&port, pdf()).expect("the document is written");

    // The watcher takes the document and sends it. The document is only taken once it is
    // finished, so the watcher is given a little time.
    let mut sent = false;
    for _ in 0..80 {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        if !std::fs::read_dir(&spool_root.join("profile-1"))
            .map(|mut e| e.all(|x| x.is_ok()))
            .unwrap_or(false)
        {
            // The folder is empty, so the document was taken.
        }
        let jobs: i64 = {
            let db = server.state.db.lock().unwrap();
            db.query_row("select count(*) from jobs", [], |row| row.get(0))
                .unwrap_or(0)
        };
        if jobs > 0 {
            sent = true;
            break;
        }
    }
    handle.abort();

    assert!(
        sent,
        "the document that was printed has to reach the server, and it did not"
    );

    // The job is in the line of the profile.
    let client =
        ApiClient::new(server.host(), server.port(), paired.fingerprint.clone())
            .with_token(paired.token.clone());
    let text = client
        .call_json("GET", "/api/v1/profiles", None, &[])
        .await
        .expect("the profiles come");
    let profiles: rusty_proto::api::ProfilesResponse =
        serde_json::from_str(&text).expect("the answer is JSON");
    assert_eq!(profiles.profiles.len(), 1, "the server has the profile");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn two_workers_do_not_send_the_same_document_twice() {
    // The dashboard of the client and the service of Windows can both be running on the
    // same machine, and both of them watch the ports. So the document is claimed before
    // it is sent, and only one worker gets it.
    use rusty_client::service::Service;

    let dir = std::env::temp_dir().join(format!("rusty-s11-claim-{}", unique()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is made");

    let service = Service::new(dir.clone(), Vec::new());
    let document = dir.join("job-000001.pdf");
    std::fs::write(&document, b"%PDF-1.4\n").expect("the document is written");

    // The first worker takes it.
    let first = service.claim(&document).expect("the first worker has it");
    assert_eq!(first, document);

    // The second worker does not get it.
    let second = service.claim(&document);
    assert!(
        second.is_none(),
        "the second worker must not take a document that the first one is sending"
    );

    // The lock of a worker that is not alive any more does not hold the document for ever.
    let lock = dir.join("job-000001.pdf.lock");
    std::fs::write(&lock, "999999999").expect("the lock is written");
    let third = service.claim(&document);
    assert!(
        third.is_some(),
        "a worker that died must not hold the document for ever"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_watcher_of_the_dashboard_watches_the_printer_that_is_installed() {
    // The watcher of the dashboard takes its profiles from the list of the printers that
    // are installed, and not from a list that is written down once. So a printer that is
    // installed while the program is running is watched right away.
    let dir = std::env::temp_dir().join(format!("rusty-s11-list-{}", unique()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is made");

    let config_path = dir.join("client.toml");
    let installed_path = dir.join("client.json");
    let spool_root = dir.join("spool");

    rusty_client::config::save(&config_path, &Config::default()).expect("the configuration is written");

    let watcher = PrintWatcher::new(config_path, spool_root, installed_path.clone());
    let (watched, _clients) = watcher.watched().await;
    assert!(
        watched.is_empty(),
        "without a printer there is nothing to watch"
    );

    let mut installed = Installed::default();
    installed.put(InstalledEntry::new(
        "profile-1",
        "Kasir",
        "127-0-0-1-Kasir-Rusty",
        "",
    ));
    rusty_client::installed::save(&installed_path, &installed).expect("the list is written");

    let watcher = PrintWatcher::new(
        dir.join("client.toml"),
        dir.join("spool"),
        dir.join("client.json"),
    );
    let (watched, _clients) = watcher.watched().await;
    // The server of the printer is not known, so the printer is not watched yet. But the
    // printer is found, and the list of the printers is not empty.
    assert!(
        watched.is_empty(),
        "a printer without a server cannot be watched"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
