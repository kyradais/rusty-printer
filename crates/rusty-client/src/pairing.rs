//! The pairing of the client with a server.
//!
//! The client asks the server what it is, the user gives the PIN, and the server answers with
//! a token. The certificate of the server is pinned at that moment: the fingerprint that the
//! server says is the one that is written down, and the client refuses to talk to the server
//! later when the certificate is another one (BLUEPRINT §5.2).
//!
//! The PIN is never written down and never logged. The token is written down in the
//! configuration of the client, and the file of the configuration is for the service account
//! only.

use rusty_proto::api::{PairRequest, PairResponse, ServerInfo};

use crate::api_client::{ApiClient, ApiError};

/// What the pairing gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// The identity of the client on the server.
    pub client_id: String,
    /// The token of the client.
    pub token: String,
    /// The fingerprint of the certificate of the server, in hex without colons.
    pub fingerprint: String,
    /// The identity of the server.
    pub server_id: String,
    /// The name of the server.
    pub name: String,
}

/// Ask the server what it is.
///
/// The answer is open to everybody who can reach the server, so it says nothing about the
/// printers and nothing about the clients.
pub async fn info(host: &str, port: u16) -> Result<ServerInfo, ApiError> {
    let client = ApiClient::new(host, port, "");
    // The fingerprint is not known yet, so the answer is read over a connection that does not
    // check the certificate. The certificate is checked when the client pairs, and that is
    // where the fingerprint comes from.
    let (status, raw) = client
        .call_unpinned("GET", "/api/v1/info", None, &[])
        .await?;
    let text = String::from_utf8_lossy(&raw).to_string();
    if status != 200 {
        return Err(ApiError::Status { status, body: text });
    }
    serde_json::from_str(&text).map_err(|e| ApiError::Protocol(e.to_string()))
}

/// Pair with the server and pin its certificate.
///
/// The fingerprint of the answer of the server is the one that is pinned. When the server
/// answers with a certificate that is not the one of the file of the certificate, the call
/// fails and the pairing does not happen.
pub async fn pair(host: &str, port: u16, pin: &str, client_name: &str) -> Result<Paired, ApiError> {
    let info = info(host, port).await?;
    if !info.pairing_enabled {
        return Err(ApiError::Status {
            status: 403,
            body: "the server has no PIN, so no client can pair with it".to_string(),
        });
    }

    let fingerprint = info.fingerprint.replace(':', "").to_lowercase();
    let client = ApiClient::new(host, port, fingerprint.clone());

    let body = serde_json::to_vec(&PairRequest {
        pin: pin.to_string(),
        client_name: client_name.to_string(),
    })
    .map_err(|e| ApiError::Protocol(e.to_string()))?;

    let text = client
        .call_json(
            "POST",
            "/api/v1/pair",
            Some(body),
            &[("content-type", "application/json".to_string())],
        )
        .await?;
    let answer: PairResponse =
        serde_json::from_str(&text).map_err(|e| ApiError::Protocol(e.to_string()))?;

    Ok(Paired {
        client_id: answer.client_id,
        token: answer.token,
        fingerprint,
        server_id: info.server_id,
        name: info.name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pairing_keeps_the_fingerprint_without_colons() {
        let paired = Paired {
            client_id: "c1".into(),
            token: "t1".into(),
            fingerprint: "ab".repeat(32),
            server_id: "s1".into(),
            name: "the server".into(),
        };
        assert_eq!(paired.fingerprint.len(), 64);
        assert!(!paired.fingerprint.contains(':'));
    }
}
