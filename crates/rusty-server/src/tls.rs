//! The certificate of the server.
//!
//! The server makes its own certificate at the first run and keeps it in the folder of the
//! server (BLUEPRINT §5.2). It is a self-signed certificate with the name of the machine and
//! the addresses of the machine in it, so a client can reach it by any of them.
//!
//! The client pins the fingerprint of the certificate after the pairing. The fingerprint is
//! the SHA-256 of the certificate in DER form, in hex, without the colons.

use std::path::Path;

use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use sha2::{Digest, Sha256};

/// The certificate of the server, with its key.
#[derive(Debug, Clone)]
pub struct TlsMaterial {
    /// The certificate in PEM form.
    pub certificate_pem: String,
    /// The key of the certificate in PEM form.
    pub key_pem: String,
    /// The fingerprint of the certificate, in hex with colons.
    pub fingerprint: String,
}

impl TlsMaterial {
    /// The fingerprint of the certificate, in hex without colons.
    ///
    /// That is the form the client pins and the form the admin reads out loud.
    pub fn fingerprint_plain(&self) -> String {
        self.fingerprint.replace(':', "")
    }
}

/// Why the certificate could not be made or read.
#[derive(Debug)]
pub enum TlsError {
    /// The certificate cannot be written or read.
    Io(String),
    /// The certificate cannot be made.
    Generate(String),
    /// The certificate that was read is not a certificate.
    Parse(String),
}

impl std::fmt::Display for TlsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TlsError::Io(why) => write!(f, "the certificate cannot be read or written: {why}"),
            TlsError::Generate(why) => write!(f, "the certificate cannot be made: {why}"),
            TlsError::Parse(why) => write!(f, "the certificate is not right: {why}"),
        }
    }
}

impl std::error::Error for TlsError {}

/// Make a certificate for the server.
///
/// The names in it are the name of the machine and every address of the machine, so a client
/// can reach the server by the name or by an address.
pub fn generate(hostname: &str, addresses: &[std::net::IpAddr]) -> Result<TlsMaterial, TlsError> {
    let mut names: Vec<String> = vec![hostname.to_string()];
    for address in addresses {
        let text = address.to_string();
        if !names.contains(&text) {
            names.push(text);
        }
    }

    let key = KeyPair::generate().map_err(|e| TlsError::Generate(e.to_string()))?;

    let mut params =
        CertificateParams::new(names.clone()).map_err(|e| TlsError::Generate(e.to_string()))?;
    let mut distinguished = DistinguishedName::new();
    distinguished.push(DnType::CommonName, hostname);
    distinguished.push(DnType::OrganizationName, "rusty-printer");
    params.distinguished_name = distinguished;

    let certificate = params
        .self_signed(&key)
        .map_err(|e| TlsError::Generate(e.to_string()))?;

    let certificate_pem = certificate.pem();
    let key_pem = key.serialize_pem();
    let fingerprint = fingerprint_of_pem(&certificate_pem)?;

    Ok(TlsMaterial {
        certificate_pem,
        key_pem,
        fingerprint,
    })
}

/// The fingerprint of a certificate in PEM form.
///
/// It is the SHA-256 of the DER form of the certificate, so it does not change when the PEM
/// is written a little differently.
pub fn fingerprint_of_pem(certificate_pem: &str) -> Result<String, TlsError> {
    let der = pem_to_der(certificate_pem)?;
    Ok(format_fingerprint(&Sha256::digest(&der)))
}

/// The fingerprint of bytes of a certificate in DER form.
pub fn fingerprint_of_der(der: &[u8]) -> String {
    format_fingerprint(&Sha256::digest(der))
}

/// Write a fingerprint as hex with colons, in the way the tools of the world write it.
pub fn format_fingerprint(digest: &[u8]) -> String {
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Take the DER bytes out of a PEM text.
pub fn pem_to_der(pem: &str) -> Result<Vec<u8>, TlsError> {
    let mut der = Vec::new();
    let mut inside = false;
    for line in pem.lines() {
        let line = line.trim();
        if line.starts_with("-----BEGIN") {
            inside = true;
            continue;
        }
        if line.starts_with("-----END") {
            inside = false;
            continue;
        }
        if inside && !line.is_empty() {
            let part = base64_decode(line)
                .ok_or_else(|| TlsError::Parse("the certificate is not base64".to_string()))?;
            der.extend_from_slice(&part);
        }
    }
    if der.is_empty() {
        return Err(TlsError::Parse(
            "the certificate has no bytes in it".to_string(),
        ));
    }
    Ok(der)
}

/// Decode base64, with the alphabet of the standard and without the padding.
///
/// The certificate is written by this program, so the padding is there. But a certificate that
/// was copied by hand may have lost it, and a fingerprint of a certificate that cannot be read
/// is not worth anything.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    engine.decode(text).ok().or_else(|| {
        base64::engine::general_purpose::STANDARD_NO_PAD
            .decode(text)
            .ok()
    })
}

/// Make the certificate of the server, or read it when it is already there.
///
/// The certificate is made once and then kept. Making a new one on every start would change
/// the fingerprint, and the clients would then refuse to talk to the server.
pub fn load_or_create(
    certificate_path: &Path,
    key_path: &Path,
    hostname: &str,
    addresses: &[std::net::IpAddr],
) -> Result<TlsMaterial, TlsError> {
    if certificate_path.exists() && key_path.exists() {
        let certificate_pem =
            std::fs::read_to_string(certificate_path).map_err(|e| TlsError::Io(e.to_string()))?;
        let key_pem = std::fs::read_to_string(key_path).map_err(|e| TlsError::Io(e.to_string()))?;
        let fingerprint = fingerprint_of_pem(&certificate_pem)?;
        return Ok(TlsMaterial {
            certificate_pem,
            key_pem,
            fingerprint,
        });
    }

    if let Some(dir) = certificate_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| TlsError::Io(e.to_string()))?;
    }

    let material = generate(hostname, addresses)?;
    std::fs::write(certificate_path, &material.certificate_pem)
        .map_err(|e| TlsError::Io(e.to_string()))?;
    std::fs::write(key_path, &material.key_pem).map_err(|e| TlsError::Io(e.to_string()))?;
    Ok(material)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn a_certificate_is_made_with_the_names_of_the_machine() {
        let material = generate("DESKTOP-TEST", &[IpAddr::from([127, 0, 0, 1])])
            .expect("the certificate is made");
        assert!(
            material.certificate_pem.contains("BEGIN CERTIFICATE"),
            "the certificate must be PEM"
        );
        assert!(
            material.key_pem.contains("BEGIN PRIVATE KEY"),
            "the key must be PEM"
        );
        let der = pem_to_der(&material.certificate_pem).expect("the bytes are there");
        assert!(
            der.windows(b"DESKTOP-TEST".len())
                .any(|window| window == b"DESKTOP-TEST"),
            "the name of the machine must be in the certificate"
        );
    }

    #[test]
    fn the_fingerprint_is_the_hash_of_the_certificate() {
        let material = generate("DESKTOP-TEST", &[]).expect("the certificate is made");
        let der = pem_to_der(&material.certificate_pem).expect("the bytes are there");
        assert_eq!(material.fingerprint, fingerprint_of_der(&der));
        assert_eq!(material.fingerprint_plain().len(), 64, "a SHA-256 in hex");
        assert!(!material.fingerprint.contains(' '));
    }

    #[test]
    fn two_certificates_are_not_the_same() {
        let one = generate("A", &[]).expect("the certificate is made");
        let two = generate("A", &[]).expect("the certificate is made");
        assert_ne!(one.fingerprint, two.fingerprint);
    }

    #[test]
    fn the_fingerprint_is_written_the_way_the_tools_write_it() {
        let digest = [0xabu8; 32];
        let text = format_fingerprint(&digest);
        assert_eq!(text.len(), 95, "32 bytes in hex with 31 colons");
        assert!(text.starts_with("ab:ab:"));
    }

    #[test]
    fn the_certificate_is_kept_when_it_is_already_there() {
        let dir = std::env::temp_dir().join(format!("rusty-tls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");
        let certificate = dir.join("cert.pem");
        let key = dir.join("key.pem");

        let first = load_or_create(&certificate, &key, "DESKTOP-TEST", &[])
            .expect("the certificate is made");
        let second = load_or_create(&certificate, &key, "DESKTOP-TEST", &[])
            .expect("the certificate is read");

        assert_eq!(first.fingerprint, second.fingerprint);
        assert_eq!(
            first.certificate_pem, second.certificate_pem,
            "the certificate must not be made again"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_text_that_is_not_a_certificate_is_refused() {
        assert!(pem_to_der("hello").is_err());
        assert!(pem_to_der("-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----").is_err());
    }
}
