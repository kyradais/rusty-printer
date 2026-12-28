//! The DTOs of the API.
//!
//! These types are the wire format between the server and the clients, so they live in the
//! shared crate. The server fills them in and the client reads them (S06).

use serde::{Deserialize, Serialize};

use crate::options::PrintOptions;

/// The answer of `GET /api/v1/info`.
///
/// It says nothing about the printers of the machine: the answer is open to everybody who can
/// reach the server, so it only says that the server is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    /// The identity of the server. It never changes, so a client can remember it.
    pub server_id: String,
    /// The name the admin gave to the server.
    pub name: String,
    /// The version of the server.
    pub version: String,
    /// Whether a client can pair at the moment.
    ///
    /// It is false when no PIN is set. A server without a PIN does not let anybody in.
    pub pairing_enabled: bool,
    /// The fingerprint of the certificate of the server, in hex.
    ///
    /// The client shows it to the user and pins it after the pairing, so a server that shows
    /// another certificate later is noticed (BLUEPRINT §5.2).
    pub fingerprint: String,
}

/// What a client sends to pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRequest {
    /// The PIN of the server.
    pub pin: String,
    /// The name of the client, so the admin can tell the clients apart.
    pub client_name: String,
}

/// What the server answers to a client that paired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairResponse {
    /// The identity of the client.
    pub client_id: String,
    /// The token that the client uses from now on.
    pub token: String,
}

/// What the server says about one profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummary {
    /// The identity of the profile.
    pub id: String,
    /// The name the admin gave to the profile.
    pub name: String,
    /// The state of the printer behind the profile.
    ///
    /// It is `unknown` when the server did not ask the print system yet. The server asks the
    /// print system when it starts, and it says `ready` or `offline` after that.
    pub printer_status: String,
    /// The options that a job gets when the client asks for nothing in particular.
    pub defaults: PrintOptions,
    /// Whether the profile is enabled on the server.
    ///
    /// A profile that is disabled is still in the list, so a client can say so when the
    /// person tries to install it. It cannot be used to print, and it is not printed on
    /// while it is disabled.
    pub enabled: bool,
    /// Whether the profile has a PIN.
    ///
    /// The PIN itself never comes back to a client. The client asks the person for it when
    /// the profile is installed, and it sends it with every job.
    pub has_pin: bool,
    /// The name of the Windows printer behind the profile.
    pub printer_name: String,
}

/// The answer of `GET /api/v1/profiles`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilesResponse {
    /// The profiles of the server.
    ///
    /// The profiles that are disabled are in here too, with `enabled` false, so a client can
    /// say that a profile cannot be used instead of saying that it does not exist.
    pub profiles: Vec<ProfileSummary>,
}

/// The answer of `POST /api/v1/profiles/{id}/jobs`.
///
/// The number of the job and its place in the line are enough for the client to show
/// something and to come back later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobAccepted {
    /// The number of the job.
    pub job_id: i64,
    /// The place of the job in the line of its profile. It is 1 for the first one.
    pub position: usize,
}

/// What the server says about one job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobStatus {
    /// The number of the job.
    pub job_id: i64,
    /// The state of the job: `queued`, `printing`, `done`, `failed` or `canceled`.
    pub state: String,
    /// The place of the job in the line, when it is waiting.
    pub position: usize,
    /// Why the job is in this state.
    pub reason: Option<String>,
    /// The options that the server really used.
    ///
    /// It is not there while the job is waiting.
    pub applied: Option<PrintOptions>,
    /// When the job came in.
    pub created_at: String,
    /// When the job was finished.
    pub finished_at: Option<String>,
}

/// The state of the print system of a printer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrinterStatus {
    /// Nobody asked yet.
    Unknown,
    /// The printer is ready to take a job.
    Ready,
    /// The printer is there, but it cannot take a job at the moment.
    Offline,
}

impl PrinterStatus {
    /// The name of the state on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            PrinterStatus::Unknown => "unknown",
            PrinterStatus::Ready => "ready",
            PrinterStatus::Offline => "offline",
        }
    }
}

impl std::fmt::Display for PrinterStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ProfileSummary {
    /// Make a summary of a profile.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        printer_status: PrinterStatus,
        defaults: PrintOptions,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            printer_status: printer_status.as_str().to_string(),
            defaults,
            enabled: true,
            has_pin: false,
            printer_name: String::new(),
        }
    }

    /// Make a summary of a profile that has everything.
    ///
    /// The three fields that came later are there: whether the profile is enabled, whether it
    /// has a PIN, and the name of the printer behind it.
    pub fn with_state(
        id: impl Into<String>,
        name: impl Into<String>,
        printer_status: PrinterStatus,
        defaults: PrintOptions,
        enabled: bool,
        has_pin: bool,
        printer_name: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            printer_status: printer_status.as_str().to_string(),
            defaults,
            enabled,
            has_pin,
            printer_name: printer_name.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_info_says_nothing_about_the_printers() {
        let info = ServerInfo {
            server_id: "abc".into(),
            name: "the server".into(),
            version: "0.1.0".into(),
            pairing_enabled: true,
            fingerprint: "00ff".into(),
        };
        let text = serde_json::to_string(&info).expect("the info serialises");
        for word in ["printer", "paper", "profile"] {
            assert!(
                !text.to_lowercase().contains(word),
                "the info should not talk about the {word}: {text}"
            );
        }
    }

    #[test]
    fn the_pair_answer_carries_the_token() {
        let answer = PairResponse {
            client_id: "c1".into(),
            token: "t1".into(),
        };
        let text = serde_json::to_string(&answer).expect("the answer serialises");
        assert!(text.contains(r#""token":"t1""#), "{text}");
    }

    #[test]
    fn the_status_has_small_names() {
        assert_eq!(PrinterStatus::Ready.as_str(), "ready");
        assert_eq!(PrinterStatus::Offline.as_str(), "offline");
        assert_eq!(PrinterStatus::Unknown.as_str(), "unknown");
    }

    #[test]
    fn a_profile_carries_its_defaults() {
        let summary = ProfileSummary::new(
            "p1",
            "Kasir",
            PrinterStatus::Ready,
            PrintOptions {
                copies: 2,
                ..PrintOptions::default()
            },
        );
        let text = serde_json::to_string(&summary).expect("the summary serialises");
        assert!(text.contains(r#""copies":2"#), "{text}");
        assert!(text.contains(r#""printer_status":"ready""#), "{text}");
    }
}
