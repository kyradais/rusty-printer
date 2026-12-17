//! The API of the server.
//!
//! The routes are the ones of BLUEPRINT §5.1. Only three of them are here in S04: `/info`,
//! `/pair` and `/profiles`. The jobs and the events come in S05 and S08.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::connect_info::ConnectInfo;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::Connection;
use rusty_proto::api::{
    PairRequest, PairResponse, PrinterStatus, ProfileSummary, ProfilesResponse, ServerInfo,
};
use rusty_proto::options::PrintOptions;

use crate::auth::{self, PairError, RateLimiter};
use crate::db;
use crate::tls::TlsMaterial;

/// The state of the server that the handlers need.
pub struct ServerState {
    /// The database of the server.
    pub db: Arc<Mutex<Connection>>,
    /// The identity of the server.
    pub server_id: String,
    /// The name of the server.
    pub name: String,
    /// The version of the server.
    pub version: String,
    /// The certificate of the server.
    pub tls: TlsMaterial,
    /// The book of the wrong PINs.
    pub limiter: Arc<Mutex<RateLimiter>>,
    /// How many wrong PINs are allowed before an address is locked out.
    pub max_pair_failures: u32,
    /// How long an address stays locked out, in seconds.
    pub lockout_seconds: u64,
}

impl ServerState {
    /// Make the state of the server.
    pub fn new(
        db: Connection,
        server_id: String,
        name: String,
        version: String,
        tls: TlsMaterial,
        max_pair_failures: u32,
        lockout_seconds: u64,
    ) -> Self {
        Self {
            db: Arc::new(Mutex::new(db)),
            server_id,
            name,
            version,
            tls,
            limiter: Arc::new(Mutex::new(RateLimiter::new(
                max_pair_failures,
                std::time::Duration::from_secs(lockout_seconds),
            ))),
            max_pair_failures,
            lockout_seconds,
        }
    }
}

/// The answer of the server when something is not right.
#[derive(Debug, serde::Serialize)]
pub struct ErrorBody {
    /// What went wrong, in a sentence a person can read.
    pub error: String,
}

/// Make the answer for a fault.
fn fail(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorBody {
            error: message.into(),
        }),
    )
        .into_response()
}

/// The version of the server.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Make the router of the API.
pub fn router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/api/v1/info", get(info))
        .route("/api/v1/pair", post(pair))
        .route("/api/v1/profiles", get(profiles))
        .with_state(state)
}

/// `GET /api/v1/info`.
///
/// It says that the server is there, and nothing else. It is open to everybody who can reach
/// the server, so it cannot say anything about the printers.
async fn info(State(state): State<Arc<ServerState>>) -> Json<ServerInfo> {
    let pairing_enabled = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::get_setting(&db, auth::PIN_SETTING_KEY)
            .expect("the setting is read")
            .is_some()
    };
    Json(ServerInfo {
        server_id: state.server_id.clone(),
        name: state.name.clone(),
        version: VERSION.to_string(),
        pairing_enabled,
        fingerprint: state.tls.fingerprint_plain(),
    })
}

/// `POST /api/v1/pair`.
///
/// The PIN is checked against the hash in the database. A wrong PIN is 401, and five wrong
/// PINs from one address lock that address out for five minutes.
async fn pair(
    State(state): State<Arc<ServerState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(request): Json<PairRequest>,
) -> Response {
    let address = peer.ip().to_string();

    {
        let limiter = state
            .limiter
            .lock()
            .expect("the lock of the book is not poisoned");
        if let Some(until) = limiter.is_locked_out(&address) {
            return fail(
                StatusCode::TOO_MANY_REQUESTS,
                PairError::LockedOut { until }.to_string(),
            );
        }
    }

    let hash = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::get_setting(&db, auth::PIN_SETTING_KEY).expect("the setting is read")
    };

    let Some(hash) = hash else {
        return fail(
            StatusCode::FORBIDDEN,
            PairError::PairingDisabled.to_string(),
        );
    };

    let right = match auth::verify_pin(&request.pin, &hash) {
        Ok(right) => right,
        Err(e) => {
            return fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
        }
    };

    if !right {
        let mut limiter = state
            .limiter
            .lock()
            .expect("the lock of the book is not poisoned");
        let until = limiter.record_failure(&address);
        let count = limiter.failure_count(&address);
        {
            let db = state
                .db
                .lock()
                .expect("the lock of the database is not poisoned");
            let _ = db::audit(
                &db,
                &now(),
                &address,
                "pair.fail",
                &format!("the PIN is wrong, {count} times"),
            );
        }
        let status = if until.is_some() {
            StatusCode::TOO_MANY_REQUESTS
        } else {
            StatusCode::UNAUTHORIZED
        };
        return fail(status, PairError::WrongPin.to_string());
    }

    {
        let mut limiter = state
            .limiter
            .lock()
            .expect("the lock of the book is not poisoned");
        limiter.record_success(&address);
    }

    let token = auth::new_token();
    let token_hash = auth::hash_token(&token);
    let client_id = new_id();
    let client = db::Client {
        id: client_id.clone(),
        name: request.client_name.clone(),
        token_hash,
        created_at: now(),
        last_seen: None,
        revoked: false,
    };
    {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::insert_client(&db, &client).expect("the client goes in the database");
        let _ = db::audit(
            &db,
            &now(),
            &address,
            "pair.ok",
            &format!("the client '{client_id}' paired"),
        );
    }

    (StatusCode::CREATED, Json(PairResponse { client_id, token })).into_response()
}

/// `GET /api/v1/profiles`.
///
/// The token has to be in the `Authorization` header as `Bearer <token>`. A token that was
/// taken away does not work, and a token that was never given does not work.
async fn profiles(
    State(state): State<Arc<ServerState>>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(token) = bearer_token(&headers) else {
        return fail(StatusCode::UNAUTHORIZED, "there is no token in the request");
    };

    let token_hash = auth::hash_token(&token);
    let client = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::find_client_by_token_hash(&db, &token_hash).expect("the client is read")
    };

    let Some(client) = client else {
        return fail(StatusCode::UNAUTHORIZED, "the token is not known");
    };
    if client.revoked {
        return fail(StatusCode::UNAUTHORIZED, "the token was taken away");
    }

    let profiles = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::list_enabled_profiles(&db).expect("the profiles are read")
    };

    let summaries: Vec<ProfileSummary> = profiles
        .into_iter()
        .map(|p| ProfileSummary::new(p.id, p.name, PrinterStatus::Unknown, p.defaults))
        .collect();

    (
        StatusCode::OK,
        Json(ProfilesResponse {
            profiles: summaries,
        }),
    )
        .into_response()
}

/// The token of the `Authorization` header.
fn bearer_token(headers: &axum::http::HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    Some(token.to_string())
}

/// The time of now, in the way the database keeps it.
pub fn now() -> String {
    // The time is written without a library on purpose: the format is the one of the ISO 8601
    // in UTC, and it only has to be the same on every machine and every year.
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc(seconds)
}

/// Write a number of seconds since 1970 as a date and a time in UTC.
pub fn format_utc(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    let (year, month, day) = date_of(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The date of a number of days since 1970, as a year, a month and a day.
///
/// The algorithm of Howard Hinnant for the days since 1970, so the answer is right for every
/// date and not only for the ones that a library was there for.
fn date_of(days: u64) -> (i64, u32, u32) {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Make an identity that nobody else has.
///
/// It is the one of the database, because that is where the identity of the server is kept.
pub use crate::db::new_id;

/// The default options of a profile that has none.
pub fn default_options() -> PrintOptions {
    PrintOptions::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_of_the_beginning_is_right() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(86_399), "1970-01-01T23:59:59Z");
        assert_eq!(format_utc(86_400), "1970-01-02T00:00:00Z");
    }

    #[test]
    fn a_leap_day_is_right() {
        // 2024-02-29T12:00:00Z
        let seconds = 1_709_208_000u64;
        assert_eq!(format_utc(seconds), "2024-02-29T12:00:00Z");
    }

    #[test]
    fn the_new_year_is_right() {
        // 2026-12-17T00:00:00Z
        let seconds = 1_797_465_600u64;
        assert_eq!(format_utc(seconds), "2026-12-17T00:00:00Z");
    }

    #[test]
    fn two_identities_are_not_the_same() {
        assert_ne!(new_id(), new_id());
        assert_eq!(new_id().len(), 32);
    }

    #[test]
    fn the_token_is_taken_out_of_the_header() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(header::AUTHORIZATION, "Bearer abc123".parse().unwrap());
        assert_eq!(bearer_token(&headers).as_deref(), Some("abc123"));
    }

    #[test]
    fn a_header_that_is_not_a_bearer_is_nothing() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(header::AUTHORIZATION, "Basic abc123".parse().unwrap());
        assert!(bearer_token(&headers).is_none());
        assert!(bearer_token(&axum::http::HeaderMap::new()).is_none());
    }
}
