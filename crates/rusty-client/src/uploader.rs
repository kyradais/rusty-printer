//! The sending of the documents to the server.
//!
//! The watcher takes a document out of the port of a profile, and the uploader sends it to the
//! server of that profile. The document is **never lost**: it stays in the folder of the
//! profile until the server has it, and a server that cannot be reached is tried again later
//! (BLUEPRINT §5.4, §5.5).
//!
//! **The order of the attempts.** A document that is refused by the server is refused for a
//! reason that will not change by trying again: it is not a PDF, or the options are not
//! right. Such a document is not kept for ever; it is moved aside, so the folder of the
//! profile does not fill up with documents that can never be sent.
//!
//! A document that could not be sent because the server was not there, or because the network
//! was down, is kept and tried again. The wait grows with every attempt, up to a limit, so a
//! server that is down for an hour does not turn into a thousand attempts a minute.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::api_client::{ApiClient, ApiError, DOC_NAME_HEADER, OPTIONS_HEADER, PROFILE_PIN_HEADER};
use rusty_proto::options::PrintOptions;

/// How many times a document is tried before it is put aside.
pub const MAX_ATTEMPTS: u32 = 12;

/// The wait before the first try again.
pub const BASE_BACKOFF: Duration = Duration::from_secs(5);

/// The longest wait between two tries.
pub const MAX_BACKOFF: Duration = Duration::from_secs(300);

/// The name of the folder where the documents that cannot be sent are put.
pub const FAILED_DIR_NAME: &str = "failed";

/// Why a document was not sent.
#[derive(Debug)]
pub enum UploadError {
    /// The server is not there, or the network is down. The document is kept and tried again.
    Retryable(String),
    /// The server refused the document. Trying again will not help.
    Refused(String),
    /// The document is not a PDF.
    NotAPdf,
    /// The document is not there, or cannot be read.
    Local(String),
}

impl std::fmt::Display for UploadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UploadError::Retryable(why) => write!(f, "the server cannot be reached: {why}"),
            UploadError::Refused(why) => write!(f, "the server refused the document: {why}"),
            UploadError::NotAPdf => write!(f, "the document is not a PDF"),
            UploadError::Local(why) => write!(f, "the document cannot be read: {why}"),
        }
    }
}

impl std::error::Error for UploadError {}

impl UploadError {
    /// Whether the document has to be kept for a later try.
    pub fn is_retryable(&self) -> bool {
        matches!(self, UploadError::Retryable(_))
    }
}

/// The wait before the attempt number `attempt`.
///
/// The wait doubles every time, up to the limit. The first attempt has no wait.
pub fn backoff(attempt: u32) -> Duration {
    if attempt == 0 {
        return Duration::ZERO;
    }
    let shift = (attempt - 1).min(16);
    let millis = BASE_BACKOFF.as_millis().saturating_mul(1u128 << shift);
    let capped = millis.min(MAX_BACKOFF.as_millis());
    Duration::from_millis(capped as u64)
}

/// What was sent, and what the server answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The number the server gave to the job.
    pub job_id: i64,
    /// The place of the job in the line of the profile.
    pub position: usize,
}

/// Send one document to the server, under a profile.
///
/// The options of the print go in the header `x-options`, and the name of the document goes in
/// the header `x-doc-name`. The name is only the file name of the document, and never a path
/// that the user typed: the server uses it for the name of the file it writes.
pub async fn send(
    client: &ApiClient,
    profile_id: &str,
    document: &Path,
    options: &PrintOptions,
) -> Result<Sent, UploadError> {
    send_with_pin(client, profile_id, document, options, None).await
}

/// Send one document to the server, under a profile, with the PIN of that profile.
///
/// The PIN of the profile goes in the header `x-profile-pin`, and the server checks it on
/// every job. A profile without a PIN takes every job, so the header is left out then.
pub async fn send_with_pin(
    client: &ApiClient,
    profile_id: &str,
    document: &Path,
    options: &PrintOptions,
    pin: Option<&str>,
) -> Result<Sent, UploadError> {
    let body = std::fs::read(document)
        .map_err(|e| UploadError::Local(format!("'{}' cannot be read: {e}", document.display())))?;
    if !body.starts_with(b"%PDF") {
        return Err(UploadError::NotAPdf);
    }

    let options_text = serde_json::to_string(options)
        .map_err(|e| UploadError::Local(format!("the options cannot be written: {e}")))?;
    let name = document
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "document.pdf".to_string());

    let mut headers = vec![
        ("content-type", "application/pdf".to_string()),
        (OPTIONS_HEADER, options_text),
        (DOC_NAME_HEADER, name),
    ];
    if let Some(pin) = pin {
        if !pin.is_empty() {
            headers.push((PROFILE_PIN_HEADER, pin.to_string()));
        }
    }

    let (status, raw) = client
        .call(
            "POST",
            &format!("/api/v1/profiles/{profile_id}/jobs"),
            Some(body),
            &headers,
        )
        .await
        .map_err(classify)?;

    let text = String::from_utf8_lossy(&raw).to_string();
    if !(200..300).contains(&status) {
        return Err(classify_status(status, &text));
    }
    let answer: rusty_proto::api::JobAccepted = serde_json::from_str(&text)
        .map_err(|e| UploadError::Refused(format!("the answer of the server is not right: {e}")))?;
    Ok(Sent {
        job_id: answer.job_id,
        position: answer.position,
    })
}

/// Say whether a fault of the client is worth trying again.
fn classify(error: ApiError) -> UploadError {
    match error {
        ApiError::Connect(why) => UploadError::Retryable(why),
        ApiError::Tls(why) => UploadError::Retryable(why),
        ApiError::Status { status, body } => classify_status(status, &body),
        ApiError::Certificate(why) => UploadError::Refused(format!(
            "the certificate of the server is not the one that is pinned: {why}"
        )),
        ApiError::Address(why) => UploadError::Refused(why),
        ApiError::Protocol(why) => UploadError::Retryable(why),
    }
}

/// Say whether an answer of the server is worth trying again.
///
/// A server that is busy, that is broken, or that is not there yet, answers with a status that
/// can change. A server that says the document is refused, or that the token is not good, will
/// say the same thing the next time.
fn classify_status(status: u16, body: &str) -> UploadError {
    match status {
        // The server is busy, or it is broken, or it is behind a load balancer that is full.
        429 | 502 | 503 | 504 => {
            UploadError::Retryable(format!("the server answered {status}: {body}"))
        }
        // The token is not good, or the client is not allowed. That does not change by waiting.
        401 | 403 => UploadError::Refused(format!("the server answered {status}: {body}")),
        _ => UploadError::Refused(format!("the server answered {status}: {body}")),
    }
}

/// The folder where the documents that cannot be sent are put.
pub fn failed_dir(profile_dir: &Path) -> PathBuf {
    profile_dir.join(FAILED_DIR_NAME)
}

/// Put a document that cannot be sent aside.
///
/// The document is **moved**, not copied, and it is never deleted. The name it gets is the
/// name it had, and a number is put in front of it so two documents of the same name do not
/// overwrite each other.
pub fn set_aside(document: &Path, profile_dir: &Path, why: &str) -> Result<PathBuf, UploadError> {
    let dir = failed_dir(profile_dir);
    std::fs::create_dir_all(&dir).map_err(|e| {
        UploadError::Local(format!(
            "the folder of the failed documents cannot be made: {e}"
        ))
    })?;

    let stem = document
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "document".to_string());
    let mut id = 1;
    let mut target = dir.join(format!("{stem}-failed-{id:03}.pdf"));
    while target.exists() {
        id += 1;
        target = dir.join(format!("{stem}-failed-{id:03}.pdf"));
    }

    match std::fs::rename(document, &target) {
        Ok(()) => {}
        Err(rename_err) => {
            let raw = rename_err.raw_os_error().unwrap_or(0);
            if raw != 17 && raw != 82 {
                return Err(UploadError::Local(format!(
                    "'{}' cannot be put aside: {rename_err}",
                    document.display()
                )));
            }
            std::fs::copy(document, &target).map_err(|e| {
                UploadError::Local(format!(
                    "'{}' cannot be copied aside: {e}",
                    document.display()
                ))
            })?;
            let _ = std::fs::remove_file(document);
        }
    }

    // Why it failed is written next to it, so the admin can read it later. The document itself
    // is never read into the log.
    let note = target.with_extension("txt");
    let _ = std::fs::write(&note, format!("{why}\n"));
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rusty-uploader-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::Instant::now().elapsed().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_wait_grows_and_is_capped() {
        assert_eq!(backoff(0), Duration::ZERO);
        assert_eq!(backoff(1), BASE_BACKOFF);
        assert_eq!(backoff(2), BASE_BACKOFF * 2);
        assert_eq!(backoff(3), BASE_BACKOFF * 4);
        assert!(backoff(30) <= MAX_BACKOFF);
    }

    #[test]
    fn a_server_that_is_not_there_is_worth_trying_again() {
        let error = classify(ApiError::Connect("no route".to_string()));
        assert!(error.is_retryable());
    }

    #[test]
    fn a_server_that_is_busy_is_worth_trying_again() {
        assert!(classify_status(503, "busy").is_retryable());
        assert!(classify_status(429, "slow down").is_retryable());
    }

    #[test]
    fn a_server_that_refuses_the_document_is_not_worth_trying_again() {
        assert!(!classify_status(415, "not a pdf").is_retryable());
        assert!(!classify_status(400, "bad options").is_retryable());
        assert!(!classify_status(401, "no token").is_retryable());
        assert!(!classify_status(403, "not yours").is_retryable());
    }

    #[test]
    fn a_certificate_that_is_not_pinned_is_not_worth_trying_again() {
        let error = classify(ApiError::Certificate("different".to_string()));
        assert!(!error.is_retryable());
    }

    #[test]
    fn a_document_that_cannot_be_sent_is_kept_and_not_deleted() {
        let dir = temp_dir("aside");
        let doc = dir.join("job-000001.pdf");
        std::fs::write(&doc, b"%PDF-1.7\nbody").unwrap();

        let target = set_aside(&doc, &dir, "the server refused it").unwrap();
        assert!(!doc.exists(), "the document must be moved, not copied");
        assert!(target.exists());
        assert!(target.starts_with(failed_dir(&dir)));
        assert!(std::fs::read_to_string(target.with_extension("txt"))
            .unwrap()
            .contains("the server refused it"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn two_documents_with_the_same_name_do_not_overwrite_each_other() {
        let dir = temp_dir("aside2");
        let doc = dir.join("job-000001.pdf");
        std::fs::write(&doc, b"%PDF-1.7\nbody").unwrap();

        let first = set_aside(&doc, &dir, "why").unwrap();
        std::fs::write(&doc, b"%PDF-1.7\nbody again").unwrap();
        let second = set_aside(&doc, &dir, "why").unwrap();

        assert_ne!(first, second);
        assert!(first.exists() && second.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_options_go_through_the_header() {
        // The header names are the ones the server reads.
        assert_eq!(OPTIONS_HEADER, "x-options");
        assert_eq!(DOC_NAME_HEADER, "x-doc-name");
        let options = PrintOptions::default();
        let text = serde_json::to_string(&options).unwrap();
        assert!(text.contains("copies"), "{text}");
    }
}
