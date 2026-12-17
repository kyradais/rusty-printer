//! The server that listens.
//!
//! It is an HTTPS server: the certificate of the server is made by the server itself, and the
//! client pins the fingerprint of it when the client pairs (BLUEPRINT §5.2).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use tokio::net::TcpListener;

use crate::api::{self, ServerState};
use crate::config::Config;
use crate::db;
use crate::tls::{self, TlsMaterial};

/// The server, ready to be started.
pub struct Server {
    /// The address the server listens on.
    pub address: SocketAddr,
    /// The state that the handlers share.
    pub state: Arc<ServerState>,
    /// The certificate of the server.
    pub tls: TlsMaterial,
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

    let database = db::open(&config.database_path())
        .map_err(|e| format!("the database cannot be opened: {e}"))?;

    let hostname = crate::config::hostname();
    let addresses = crate::config::local_addresses();
    let tls = tls::load_or_create(
        &config.certificate_path(),
        &config.key_path(),
        &hostname,
        &addresses,
    )
    .map_err(|e| e.to_string())?;

    let server_id = db::get_setting(&database, "server_id")
        .map_err(|e| e.to_string())?
        .unwrap_or_else(api::new_id);

    let state = Arc::new(ServerState::new(
        database,
        server_id,
        config.name.clone(),
        api::VERSION.to_string(),
        tls.clone(),
        config.max_pair_failures,
        config.lockout_seconds,
    ));

    Ok(Server {
        address: config.listen,
        state,
        tls,
    })
}

/// The router of the server.
pub fn router(server: &Server) -> Router {
    api::router(server.state.clone())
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
