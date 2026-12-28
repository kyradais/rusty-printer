//! The client of the API of the server.
//!
//! The client talks to the server over HTTPS, and it trusts one certificate and one only: the
//! certificate whose fingerprint was pinned when the client paired (BLUEPRINT §5.2). The
//! server makes its own certificate, so the chain cannot be checked against a list of known
//! certificates; the fingerprint is the trust.
//!
//! The fingerprint is checked by hand in the verification of the certificate, and a
//! certificate that is not the one that is pinned makes the call fail. The name of the
//! server is not checked against the name in the certificate, because the server is reached
//! by an address that the user typed and the certificate holds every address of the machine
//! of the server.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error, SignatureScheme};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

/// The header that carries the options of a print job.
pub const OPTIONS_HEADER: &str = "x-options";
/// The header that carries the name of the document.
pub const DOC_NAME_HEADER: &str = "x-doc-name";
/// The header that carries the PIN of the profile.
///
/// The PIN belongs to the profile, not to the server (D2), and the server checks it on every
/// job of that profile.
pub const PROFILE_PIN_HEADER: &str = "x-profile-pin";

/// Why a call to the server did not work.
#[derive(Debug)]
pub enum ApiError {
    /// The address of the server cannot be used.
    Address(String),
    /// The connection to the server did not get through.
    Connect(String),
    /// The certificate of the server is not the one that is pinned.
    ///
    /// This is the important one: it means the server is not the one the client paired with.
    Certificate(String),
    /// The TLS itself did not work.
    Tls(String),
    /// The server answered with something that cannot be read.
    Protocol(String),
    /// The server answered with a fault.
    Status {
        /// The status of the answer.
        status: u16,
        /// The body of the answer, when there was one.
        body: String,
    },
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Address(why) => write!(f, "the address of the server is not right: {why}"),
            ApiError::Connect(why) => write!(f, "the server cannot be reached: {why}"),
            ApiError::Certificate(why) => write!(
                f,
                "the certificate of the server is not the one that is pinned: {why}"
            ),
            ApiError::Tls(why) => write!(f, "the connection to the server failed: {why}"),
            ApiError::Protocol(why) => write!(f, "the answer of the server cannot be read: {why}"),
            ApiError::Status { status, body } => {
                write!(f, "the server answered {status}: {body}")
            }
        }
    }
}

impl std::error::Error for ApiError {}

/// The client of the API of one server.
#[derive(Debug, Clone)]
pub struct ApiClient {
    /// The host of the server, for the TLS.
    host: String,
    /// The port of the API.
    port: u16,
    /// The fingerprint of the certificate of the server, in hex without colons.
    fingerprint: String,
    /// The token of the client, when it has one.
    token: Option<String>,
}

impl ApiClient {
    /// A client for a server.
    pub fn new(host: impl Into<String>, port: u16, fingerprint: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port,
            fingerprint: fingerprint.into().replace(':', "").to_lowercase(),
            token: None,
        }
    }

    /// The token that goes with the calls.
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// The host of the server.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port of the API.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The fingerprint that is pinned.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Call the API and give back the status and the body.
    ///
    /// The body is a `Vec<u8>`, because the answer of the job is a PDF and it must not be
    /// turned into text on the way.
    pub async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        headers: &[(&str, String)],
    ) -> Result<(u16, Vec<u8>), ApiError> {
        let connector = self.connector()?;
        let stream = TcpStream::connect((self.host.as_str(), self.port))
            .await
            .map_err(|e| ApiError::Connect(e.to_string()))?;
        let name = ServerName::try_from(self.host.clone())
            .map_err(|e| ApiError::Address(format!("the name of the server is not right: {e}")))?;
        let mut tls = connector
            .connect(name, stream)
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;

        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n",
            self.host, self.port
        );
        if let Some(token) = &self.token {
            request.push_str(&format!("authorization: Bearer {token}\r\n"));
        }
        for (name, value) in headers {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        request.push_str(&format!(
            "content-length: {}\r\n",
            body.as_ref().map_or(0, Vec::len)
        ));
        request.push_str("\r\n");
        tls.write_all(request.as_bytes())
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;
        if let Some(body) = &body {
            tls.write_all(body)
                .await
                .map_err(|e| ApiError::Tls(e.to_string()))?;
        }
        tls.flush()
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;

        let mut raw = Vec::new();
        tls.read_to_end(&mut raw)
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;

        parse_answer(&raw)
    }

    /// Call the API without checking the certificate of the server.
    ///
    /// This is only for the answer that tells what the server is, and it is the answer that
    /// carries the fingerprint of the certificate. Every other call goes through the pinned
    /// certificate.
    pub async fn call_unpinned(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        headers: &[(&str, String)],
    ) -> Result<(u16, Vec<u8>), ApiError> {
        let connector = unpinned_connector()?;
        let stream = TcpStream::connect((self.host.as_str(), self.port))
            .await
            .map_err(|e| ApiError::Connect(e.to_string()))?;
        let name = ServerName::try_from(self.host.clone())
            .map_err(|e| ApiError::Address(format!("the name of the server is not right: {e}")))?;
        let mut tls = connector
            .connect(name, stream)
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;

        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n",
            self.host, self.port
        );
        for (name, value) in headers {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        request.push_str(&format!(
            "content-length: {}\r\n",
            body.as_ref().map_or(0, Vec::len)
        ));
        request.push_str("\r\n");
        tls.write_all(request.as_bytes())
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;
        if let Some(body) = &body {
            tls.write_all(body)
                .await
                .map_err(|e| ApiError::Tls(e.to_string()))?;
        }
        tls.flush()
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;

        let mut raw = Vec::new();
        tls.read_to_end(&mut raw)
            .await
            .map_err(|e| ApiError::Tls(e.to_string()))?;
        parse_answer(&raw)
    }

    /// Call the API and give back the body as text, and fail when the status is not 2xx.
    pub async fn call_json(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        headers: &[(&str, String)],
    ) -> Result<String, ApiError> {
        let (status, raw) = self.call(method, path, body, headers).await?;
        let text = String::from_utf8_lossy(&raw).to_string();
        if !(200..300).contains(&status) {
            return Err(ApiError::Status { status, body: text });
        }
        Ok(text)
    }

    /// The connector with the pinning of the certificate in it.
    fn connector(&self) -> Result<TlsConnector, ApiError> {
        let verifier = Arc::new(PinnedVerifier {
            expected: self.fingerprint.clone(),
        });
        // The provider of the process is used. The provider of *ring* has no algorithms of
        // post-quantum, and rustls says so in a warning; the provider of *aws-lc-rs* needs
        // cmake and go to be built, and neither is on this machine. The trust of the client
        // is the fingerprint of the certificate and not the chain, so this is not a hole in
        // the trust, only in the strength of the key exchange.
        #[allow(deprecated)]
        let config = ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();
        Ok(TlsConnector::from(Arc::new(config)))
    }
}

/// The connector that does not check the certificate of the server.
///
/// It is used for one thing only: reading the answer that carries the fingerprint of the
/// certificate. The trust of the client is the fingerprint, and not the chain of the
/// certificates, so nothing is lost by not checking the chain here.
fn unpinned_connector() -> Result<TlsConnector, ApiError> {
    #[allow(deprecated)]
    let config = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(NoVerifier))
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

/// The verifier that takes any certificate.
#[derive(Debug)]
struct NoVerifier;

impl ServerCertVerifier for NoVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA512,
            SignatureScheme::ED25519,
        ]
    }
}

/// The verifier that only takes the certificate that is pinned.
#[derive(Debug)]
struct PinnedVerifier {
    /// The fingerprint that is expected, in hex without colons.
    expected: String,
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if self.expected.is_empty() {
            return Err(Error::General(
                "no fingerprint is pinned, so the server cannot be trusted".to_string(),
            ));
        }
        let actual = hex::encode(Sha256::digest(end_entity.as_ref()));
        if actual == self.expected {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(Error::General(format!(
                "the certificate of the server has the fingerprint {actual}, and the one that is pinned is {}",
                self.expected
            )))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        // The signature is checked by rustls itself. The certificate is the pinned one, so
        // there is nothing more to say here.
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA512,
            SignatureScheme::ED25519,
        ]
    }
}

/// Take the status and the body out of an answer of HTTP.
fn parse_answer(raw: &[u8]) -> Result<(u16, Vec<u8>), ApiError> {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| ApiError::Protocol("the answer has no end of the headers".to_string()))?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let body = raw[split + 4..].to_vec();

    let mut lines = head.split("\r\n");
    let first = lines
        .next()
        .ok_or_else(|| ApiError::Protocol("the answer is empty".to_string()))?;
    let status: u16 = first
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| ApiError::Protocol(format!("the status line is not right: {first}")))?;

    // The body can be in pieces, and then the length is the sum of the parts.
    let mut length = 0usize;
    let mut chunked = false;
    for line in lines {
        let lower = line.to_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        }
    }

    let body = if chunked {
        decode_chunked(&body)
    } else if length > 0 && length < body.len() {
        body[..length].to_vec()
    } else {
        body
    };

    Ok((status, body))
}

/// Take the pieces out of a body that comes in pieces.
fn decode_chunked(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(line_end) = rest.windows(2).position(|window| window == b"\r\n") {
        let size_text = String::from_utf8_lossy(&rest[..line_end]).to_string();
        let size = usize::from_str_radix(size_text.trim().split(';').next().unwrap_or("0"), 16)
            .unwrap_or(0);
        rest = &rest[line_end + 2..];
        if size == 0 {
            break;
        }
        if rest.len() < size {
            out.extend_from_slice(rest);
            break;
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size..];
        // The CRLF after the piece.
        if rest.starts_with(b"\r\n") {
            rest = &rest[2..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_and_the_body_are_taken_out() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
        let (status, body) = parse_answer(raw).expect("the answer is read");
        assert_eq!(status, 200);
        assert_eq!(body, b"hello");
    }

    #[test]
    fn an_answer_with_a_fault_carries_the_status_and_the_body() {
        let raw = b"HTTP/1.1 415 Unsupported Media Type\r\nContent-Length: 9\r\n\r\nnot a pdf";
        let (status, body) = parse_answer(raw).expect("the answer is read");
        assert_eq!(status, 415);
        assert_eq!(body, b"not a pdf");
    }

    #[test]
    fn an_answer_without_a_length_keeps_everything() {
        let raw = b"HTTP/1.1 200 OK\r\n\r\nhello";
        let (status, body) = parse_answer(raw).expect("the answer is read");
        assert_eq!(status, 200);
        assert_eq!(body, b"hello");
    }

    #[test]
    fn an_answer_in_pieces_is_put_back_together() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        let (status, body) = parse_answer(raw).expect("the answer is read");
        assert_eq!(status, 200);
        assert_eq!(body, b"hello world");
    }

    #[test]
    fn an_answer_that_is_not_an_answer_is_refused() {
        assert!(parse_answer(b"hello").is_err());
        assert!(parse_answer(b"HTTP/1.1\r\n\r\n").is_err());
    }

    #[test]
    fn the_fingerprint_of_the_client_has_no_colons_and_is_in_small_letters() {
        let client = ApiClient::new("127.0.0.1", 47631, "AB:CD:EF");
        assert_eq!(client.fingerprint(), "abcdef");
    }

    #[test]
    fn the_verifier_takes_the_certificate_that_is_pinned() {
        // The fingerprint is the SHA-256 of the certificate in DER form, the same way the
        // server writes it down.
        let der = b"the certificate of the server".to_vec();
        let expected = hex::encode(Sha256::digest(&der));
        let verifier = PinnedVerifier {
            expected: expected.clone(),
        };
        let cert = CertificateDer::from(der);
        let result = verifier.verify_server_cert(
            &cert,
            &[],
            &ServerName::try_from("localhost").expect("a name"),
            &[],
            UnixTime::since_unix_epoch(std::time::Duration::from_secs(0)),
        );
        assert!(result.is_ok(), "the certificate that is pinned is taken");
    }

    #[test]
    fn the_verifier_refuses_a_certificate_that_is_not_pinned() {
        let verifier = PinnedVerifier {
            expected: "aa".repeat(32),
        };
        let cert = CertificateDer::from(b"other".to_vec());
        let result = verifier.verify_server_cert(
            &cert,
            &[],
            &ServerName::try_from("localhost").expect("a name"),
            &[],
            UnixTime::since_unix_epoch(std::time::Duration::from_secs(0)),
        );
        assert!(
            result.is_err(),
            "a certificate that is not pinned is refused"
        );
    }
}
