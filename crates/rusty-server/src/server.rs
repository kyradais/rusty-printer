//! The server that listens.
//!
//! It is an HTTPS server: the certificate of the server is made by the server itself, and the
//! client pins the fingerprint of it when the client pairs (BLUEPRINT §5.2).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use tokio::net::TcpListener;

use crate::api::{self, ServerState};
use crate::backend::{fake::FakePrintBackend, sumatra::SumatraBackend, PrintBackend};
use crate::config::Config;
use crate::db;
use crate::queue::Queue;
use crate::tls::{self, TlsMaterial};
use crate::worker::Worker;

/// The server, ready to be started.
#[derive(Clone)]
pub struct Server {
    /// The address the server listens on.
    pub address: SocketAddr,
    /// The state that the handlers share.
    pub state: Arc<ServerState>,
    /// The certificate of the server.
    pub tls: TlsMaterial,
    /// The queue of the server.
    pub queue: Arc<Queue>,
}

/// Make the server: the database, the certificate, the state and the router.
///
/// The certificate is made when it is not there yet, and it is kept afterwards, because the
/// clients pin its fingerprint and a new certificate would look like another server.
pub fn build(config: &Config) -> Result<Server, String> {
    config.make_dirs().map_err(|e| {
        format!(
            "the folder '{}' cannot be made: {e}",
            config.data_dir.display()
        )
    })?;

    let hostname = crate::config::hostname();
    let addresses = crate::config::local_addresses();
    let tls = tls::load_or_create(
        &config.certificate_path(),
        &config.key_path(),
        &hostname,
        &addresses,
    )
    .map_err(|e| e.to_string())?;

    let server_id = {
        let connection = db::open(&config.database_path())
            .map_err(|e| format!("the database cannot be opened: {e}"))?;
        db::get_setting(&connection, "server_id")
            .map_err(|e| e.to_string())?
            .unwrap_or_else(api::new_id)
    };

    // The backend is the way the server prints. On Windows that is SumatraPDF; everywhere
    // else it is the fake one, so the queue can be tested without a printer.
    let backend: Arc<dyn PrintBackend> = if cfg!(windows) {
        Arc::new(SumatraBackend::with_default_path(Box::new(
            crate::backend::powershell::PowerShellPrinterLister,
        )))
    } else {
        Arc::new(FakePrintBackend::new(config.spool_dir().join("printed")))
    };

    // The database is opened once and shared by the state and the queue, so there is one
    // connection to the file and not two that could write over each other.
    let shared_db = Arc::new(std::sync::Mutex::new(
        db::open(&config.database_path()).map_err(|e| e.to_string())?,
    ));

    let queue = Arc::new(Queue::new(shared_db.clone(), backend, config.spool_dir()));

    // The jobs that were being printed when the server stopped did not finish, so they go
    // back in the queue. Nothing is lost.
    let recovered = queue.recover();
    if recovered > 0 {
        println!("{recovered} job(s) go back in the queue after the restart");
    }

    let state = Arc::new(ServerState::new(
        shared_db,
        server_id,
        config.name.clone(),
        api::VERSION.to_string(),
        tls.clone(),
        api::Limits {
            max_pair_failures: config.max_pair_failures,
            lockout_seconds: config.lockout_seconds,
            max_body_bytes: config.max_body_bytes,
        },
        queue.clone(),
        config.listen.port(),
    ));

    Ok(Server {
        address: config.listen,
        state,
        tls,
        queue,
    })
}

/// Start the workers of the server.
///
/// One worker per profile. The workers of two profiles do not wait for each other, so two
/// printers print at the same time.
///
/// The list of the profiles is looked at again every few seconds, because the admin can add a
/// profile while the server runs. A profile that is added after the server started gets its
/// worker that way, and a job that goes to it does not wait for a restart.
pub fn start_workers(server: &Server) {
    server.queue.refresh_printers();

    let dispatcher = server.clone();
    tokio::spawn(async move {
        let mut running: std::collections::HashSet<String> = std::collections::HashSet::new();

        loop {
            let profiles = {
                let db = dispatcher
                    .state
                    .db
                    .lock()
                    .expect("the lock of the database is not poisoned");
                db::list_enabled_profiles(&db).unwrap_or_default()
            };

            for profile in profiles {
                if running.contains(&profile.id) {
                    continue;
                }
                running.insert(profile.id.clone());
                let worker = Worker::new(
                    dispatcher.queue.clone(),
                    &profile.id,
                    &profile.windows_printer,
                );
                tokio::spawn(worker.run());
            }

            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    });

    // The spool is cleaned once a day. The documents of the jobs that are finished are taken
    // away when they are older than the time that is kept, and the rows of the jobs stay,
    // because the history is worth more than the document.
    let server = server.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
            server.queue.retention();
        }
    });
}

/// The router of the server.
pub fn router(server: &Server) -> Router {
    api::router(server.state.clone())
}

/// The router of the admin: the dashboard and the API of the admin.
///
/// It is a router of its own, on a port of its own, and it is bound to `127.0.0.1` only.
pub fn admin_router(server: &Server) -> Router {
    crate::admin_api::router(server.state.clone())
}

/// Start the admin API and the dashboard, and listen.
///
/// The listener is bound to the loopback only, so nothing outside this machine can reach the
/// dashboard or the API of the admin. There is one admin on the machine and there is no
/// login, so the loopback is the thing that keeps the dashboard to the admin.
pub async fn listen_admin(server: Server) -> std::io::Result<SocketAddr> {
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], crate::admin_api::ADMIN_PORT));
    let listener = TcpListener::bind(address).await?;
    let bound = listener.local_addr()?;

    let app = admin_router(&server);

    tokio::spawn(async move {
        // The dashboard is plain HTTP on the loopback. It does not need a certificate,
        // because it never leaves this machine.
        let _ = axum::serve(listener, app.into_make_service()).await;
    });

    Ok(bound)
}

/// Start the server and listen.
///
/// The listener is bound before the future is returned, so a caller knows the port even when
/// the port was 0 and the machine gave one of its own.
pub async fn listen(server: Server) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind(server.address).await?;
    let address = listener.local_addr()?;

    let tls_config = axum_server::tls_rustls::RustlsConfig::from_pem(
        server.tls.certificate_pem.clone().into_bytes(),
        server.tls.key_pem.clone().into_bytes(),
    )
    .await?;

    let app = router(&server);

    tokio::spawn(async move {
        let Ok(std_listener) = listener.into_std() else {
            return;
        };
        let Ok(builder) = axum_server::from_tcp_rustls(std_listener, tls_config) else {
            return;
        };
        let _ = builder
            .serve(app.into_make_service_with_connect_info::<SocketAddr>())
            .await;
    });

    Ok(address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn the_server_makes_its_certificate_and_keeps_it() {
        let dir = std::env::temp_dir().join(format!("rusty-server-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = Config::with_data_dir(&dir);

        let one = build(&config).expect("the server is made");
        let two = build(&config).expect("the server is made again");

        assert_eq!(
            one.tls.fingerprint, two.tls.fingerprint,
            "the certificate must not be made again"
        );
        assert!(
            config.certificate_path().exists(),
            "the certificate must be on the disk"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_server_keeps_its_identity() {
        let dir = std::env::temp_dir().join(format!("rusty-server-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = Config::with_data_dir(&dir);

        let one = build(&config).expect("the server is made");
        let two = build(&config).expect("the server is made again");
        assert_eq!(one.state.server_id, two.state.server_id);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
