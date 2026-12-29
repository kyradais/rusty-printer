//! The API of the server.
//!
//! The routes are the ones of BLUEPRINT §5.1. Only three of them are here in S04: `/info`,
//! `/pair` and `/profiles`. The jobs and the events come in S05 and S08.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::connect_info::ConnectInfo;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::Connection;
use rusty_proto::api::{
    JobAccepted, JobStatus, PairRequest, PairResponse, PrinterStatus, ProfileSummary,
    ProfilesResponse, ServerInfo,
};
use rusty_proto::options::PrintOptions;

use crate::auth::{self, PairError, RateLimiter};
use crate::db;
use crate::queue::Queue;
use crate::tls::TlsMaterial;

/// The limits of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How many wrong PINs are allowed from one address before it is locked out.
    pub max_pair_failures: u32,
    /// How long an address stays locked out, in seconds.
    pub lockout_seconds: u64,
    /// The largest document the API takes, in bytes.
    pub max_body_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_pair_failures: 5,
            lockout_seconds: 300,
            max_body_bytes: 100 * 1024 * 1024,
        }
    }
}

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
    /// The queue of the server.
    pub queue: Arc<Queue>,
    /// The largest document the API takes, in bytes.
    pub max_body_bytes: usize,
    /// The port of the API of the clients.
    ///
    /// The dashboard shows it, so the admin can give the right address to a client.
    pub api_port: u16,
}

impl ServerState {
    /// Make the state of the server.
    pub fn new(
        db: Arc<Mutex<Connection>>,
        server_id: String,
        name: String,
        version: String,
        tls: TlsMaterial,
        limits: Limits,
        queue: Arc<Queue>,
        api_port: u16,
    ) -> Self {
        Self {
            db,
            server_id,
            name,
            version,
            tls,
            limiter: Arc::new(Mutex::new(RateLimiter::new(
                limits.max_pair_failures,
                std::time::Duration::from_secs(limits.lockout_seconds),
            ))),
            max_pair_failures: limits.max_pair_failures,
            lockout_seconds: limits.lockout_seconds,
            queue,
            max_body_bytes: limits.max_body_bytes,
            api_port,
        }
    }

    /// The largest document the API takes, in bytes.
    pub fn queue_max_body_bytes(&self) -> usize {
        self.max_body_bytes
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
        .route("/api/v1/profiles/{profile_id}/jobs", post(submit_job))
        .route("/api/v1/profiles/{profile_id}/check-pin", post(check_profile_pin))
        .route("/api/v1/profiles/{profile_id}/jobs", get(profile_queue))
        .route("/api/v1/jobs/{job_id}", get(job_status).delete(cancel_job))
        .with_state(state)
}

/// `GET /api/v1/info`.
///
/// It says that the server is there, and nothing else. It is open to everybody who can reach
/// the server, so it cannot say anything about the printers.
async fn info(State(state): State<Arc<ServerState>>) -> Json<ServerInfo> {
    // The PIN of the server is not asked for any more (D2): the PIN belongs to the
    // profile, and the client asks for it when the profile is installed.
    //
    // The old PIN of the server stays in the database as it is, and when it is there it is
    // still checked when a client pairs, so a client of the old kind keeps working.
    let pairing_enabled = true;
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

    // There is no PIN of the server any more (D2). When the old PIN is still in the
    // database, it is still checked, so a client of the old kind keeps working. When there
    // is none, the pairing goes through: the gate of a profile is the PIN of the profile.
    let right = match hash {
        Some(hash) => match auth::verify_pin(&request.pin, &hash) {
            Ok(right) => right,
            Err(e) => {
                return fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
            }
        },
        None => true,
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

    // Every profile comes back, the ones that are disabled too.
    //
    // A profile that is disabled cannot be installed on a client, and it cannot be used to
    // print. But the client has to be able to say so when the person tries to install it,
    // and it can only say that if the profile is in the list with `enabled` false. A
    // profile that is not in the list at all would look like a profile that does not exist.
    let profiles = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::list_profiles(&db).expect("the profiles are read")
    };

    let summaries: Vec<ProfileSummary> = profiles
        .into_iter()
        .map(|p| {
            ProfileSummary::with_state(
                p.id,
                p.name,
                PrinterStatus::Unknown,
                p.defaults,
                p.enabled,
                p.pin_hash.is_some(),
                p.windows_printer,
            )
        })
        .collect();

    (
        StatusCode::OK,
        Json(ProfilesResponse {
            profiles: summaries,
        }),
    )
        .into_response()
}

/// Find the client that a token belongs to.
///
/// It gives back the identity of the client, or `None` when the token is not known or when
/// it was taken away.
fn authenticate(state: &ServerState, headers: &axum::http::HeaderMap) -> Option<String> {
    let token = bearer_token(headers)?;
    let token_hash = auth::hash_token(&token);
    let client = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::find_client_by_token_hash(&db, &token_hash)
            .ok()
            .flatten()?
    };
    if client.revoked {
        return None;
    }
    Some(client.id)
}

/// `GET /api/v1/profiles/{profile_id}/jobs`.
///
/// The jobs of a profile that are waiting. The tray of the client shows this, so a person
/// sees how long the line is on the server of a profile.
async fn profile_queue(
    State(state): State<Arc<ServerState>>,
    Path(profile_id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Response {
    if authenticate(&state, &headers).is_none() {
        return fail(StatusCode::UNAUTHORIZED, "there is no token in the request");
    }

    let profile = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::get_profile(&db, &profile_id).ok().flatten()
    };
    let Some(profile) = profile else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("the profile '{profile_id}' is not there"),
        );
    };

    let jobs = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::list_queued_jobs(&db, &profile_id).unwrap_or_default()
    };

    let out: Vec<serde_json::Value> = jobs
        .iter()
        .map(|job| {
            serde_json::json!({
                "job_id": job.id,
                "state": job.state,
                "doc_name": job.doc_name,
                "created_at": job.created_at,
            })
        })
        .collect();

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "profile_id": profile.id,
            "profile_name": profile.name,
            "enabled": profile.enabled,
            "waiting": out.len(),
            "jobs": out,
        })),
    )
        .into_response()
}

/// `POST /api/v1/profiles/{profile_id}/check-pin`.
///
/// It says whether the PIN of the profile is the right one. The client asks this before it
/// installs the printer of the profile, so a wrong PIN is said at once and not at the first
/// print (D2).
///
/// The PIN of the profile goes in the header `X-Profile-Pin`. The PIN never comes back.
async fn check_profile_pin(
    State(state): State<Arc<ServerState>>,
    Path(profile_id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(client_id) = authenticate(&state, &headers) else {
        return fail(StatusCode::UNAUTHORIZED, "there is no token in the request");
    };
    let _ = client_id;

    let profile = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::get_profile(&db, &profile_id).ok().flatten()
    };
    let Some(profile) = profile else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("the profile '{profile_id}' is not there"),
        );
    };

    let Some(hash) = profile.pin_hash.as_deref() else {
        // A profile without a PIN takes every job, so there is nothing to check.
        return (StatusCode::OK, Json(serde_json::json!({ "ok": true, "has_pin": false })))
            .into_response();
    };

    let given = headers
        .get("x-profile-pin")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let right = match auth::verify_pin(given, hash) {
        Ok(right) => right,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    if !right {
        return fail(
            StatusCode::UNAUTHORIZED,
            format!("the PIN of the profile '{profile_id}' is wrong"),
        );
    }

    (StatusCode::OK, Json(serde_json::json!({ "ok": true, "has_pin": true }))).into_response()
}

/// `POST /api/v1/profiles/{profile_id}/jobs`.
///
/// The body is the document itself: the PDF that the *Microsoft Print To PDF* driver wrote.
/// The options travel in the `X-Options` header, next to the document, because they are not
/// inside the document any more.
///
/// The answer carries the number of the job and its place in the line, and the header
/// `X-Applied-Options` carries the settings that the server will really use.
async fn submit_job(
    State(state): State<Arc<ServerState>>,
    Path(profile_id): Path<String>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Some(client_id) = authenticate(&state, &headers) else {
        return fail(StatusCode::UNAUTHORIZED, "there is no token in the request");
    };

    // The document is always a PDF. A body that is not a PDF is refused, and it is never
    // changed on the server.
    if !body.starts_with(b"%PDF") {
        return fail(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the document is not a PDF, and the server does not change it",
        );
    }
    if body.is_empty() {
        return fail(StatusCode::BAD_REQUEST, "the document is empty");
    }
    if body.len() > state.queue_max_body_bytes() {
        return fail(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!(
                "the document is {} bytes, and the server takes at most {}",
                body.len(),
                state.queue_max_body_bytes()
            ),
        );
    }

    // The options come from the network, so they are untrusted. A field that is not known is
    // an error, not something to ignore.
    let options = match options_from_header(&headers) {
        Ok(options) => options,
        Err(why) => return fail(StatusCode::BAD_REQUEST, why),
    };
    if let Err(why) = options.validate() {
        return fail(StatusCode::BAD_REQUEST, why);
    }

    // The profile has to be there and it has to be on.
    let profile = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::get_profile(&db, &profile_id).ok().flatten()
    };
    let Some(profile) = profile else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("the profile '{profile_id}' is not there"),
        );
    };
    if !profile.enabled {
        return fail(
            StatusCode::FORBIDDEN,
            format!("the profile '{profile_id}' is turned off"),
        );
    }

    // The PIN of the profile is checked on every job (D2). The PIN belongs to the profile,
    // not to the server, and it never comes back to the client: only its hash is kept.
    //
    // A profile without a PIN takes every job. A profile with a PIN takes only the jobs
    // that carry the right PIN in the header `X-Profile-Pin`.
    if let Some(hash) = profile.pin_hash.as_deref() {
        let given = headers
            .get("x-profile-pin")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        let right = match auth::verify_pin(given, hash) {
            Ok(right) => right,
            Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        };
        if !right {
            return fail(
                StatusCode::UNAUTHORIZED,
                format!("the PIN of the profile '{profile_id}' is wrong"),
            );
        }
    }

    // The options of the profile are the ones that are used when the client asks for
    // nothing in particular. The client wins for the values it does send.
    let mut wanted = profile.defaults;
    wanted.copies = options.copies;
    wanted.sides = options.sides;
    wanted.color = options.color;
    wanted.media = options.media;
    wanted.orientation = options.orientation;
    wanted.pages = options.pages;

    let doc_name = headers
        .get("x-doc-name")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());
    let format = headers
        .get("x-doc-format")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());

    let queue = state.queue.clone();
    let (job, position) =
        match queue.enqueue(&profile_id, &client_id, doc_name, format, &body, wanted) {
            Ok(answer) => answer,
            Err(error) => return fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
        };

    // The server is the supervisor, so it says what it will really use. The printer is not
    // asked again here, because that means starting PowerShell on Windows; the list of the
    // printers is kept and refreshed by the server.
    let (applied, notes) = queue.supervise(&profile.windows_printer, &job.options);
    let applied_header = serde_json::to_string(&applied).unwrap_or_else(|_| "{}".to_string());

    let mut response = (
        StatusCode::ACCEPTED,
        Json(JobAccepted {
            job_id: job.id,
            position,
        }),
    )
        .into_response();
    if !notes.is_empty() {
        response.headers_mut().insert(
            "x-notes",
            header::HeaderValue::from_str(&notes.join("; ")).unwrap_or_else(|_| {
                header::HeaderValue::from_static("the server changed the options")
            }),
        );
    }
    response.headers_mut().insert(
        header::HeaderName::from_static("x-applied-options"),
        header::HeaderValue::from_str(&applied_header)
            .unwrap_or_else(|_| header::HeaderValue::from_static("{}")),
    );
    response
}

/// `GET /api/v1/jobs/{job_id}`.
///
/// Only the client that sent the job can read it.
async fn job_status(
    State(state): State<Arc<ServerState>>,
    Path(job_id): Path<i64>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(client_id) = authenticate(&state, &headers) else {
        return fail(StatusCode::UNAUTHORIZED, "there is no token in the request");
    };

    let Some(job) = state.queue.job(job_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("the job '{job_id}' is not there"),
        );
    };
    if job.client_id != client_id {
        return fail(
            StatusCode::FORBIDDEN,
            format!("the job '{job_id}' is not of this client"),
        );
    }

    let position = if job.state == "queued" {
        state.queue.position(job_id)
    } else {
        0
    };

    (
        StatusCode::OK,
        Json(JobStatus {
            job_id: job.id,
            state: job.state,
            position,
            reason: job.reason,
            applied: job.applied,
            created_at: job.created_at,
            finished_at: job.finished_at,
        }),
    )
        .into_response()
}

/// `DELETE /api/v1/jobs/{job_id}`.
///
/// It cancels a job that is still waiting. A job that is being printed is not cancelled,
/// because the print cannot be stopped once it has started.
async fn cancel_job(
    State(state): State<Arc<ServerState>>,
    Path(job_id): Path<i64>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(client_id) = authenticate(&state, &headers) else {
        return fail(StatusCode::UNAUTHORIZED, "there is no token in the request");
    };

    let Some(job) = state.queue.job(job_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("the job '{job_id}' is not there"),
        );
    };
    if job.client_id != client_id {
        return fail(
            StatusCode::FORBIDDEN,
            format!("the job '{job_id}' is not of this client"),
        );
    }

    match state.queue.cancel(job_id) {
        Ok(true) => (
            StatusCode::OK,
            Json(JobStatus {
                job_id,
                state: "canceled".to_string(),
                position: 0,
                reason: Some("it was cancelled by the client".to_string()),
                applied: job.applied,
                created_at: job.created_at,
                finished_at: None,
            }),
        )
            .into_response(),
        Ok(false) => fail(
            StatusCode::CONFLICT,
            format!("the job '{job_id}' is not waiting any more"),
        ),
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

/// Read the options of a job from the `X-Options` header.
///
/// The header is untrusted input (BLUEPRINT §0.11): only the fields that are known are
/// taken, and a field that is not known is an error.
fn options_from_header(headers: &axum::http::HeaderMap) -> Result<PrintOptions, String> {
    let Some(value) = headers.get("x-options") else {
        return Ok(PrintOptions::default());
    };
    let text = value
        .to_str()
        .map_err(|_| "the header X-Options is not text".to_string())?;
    if text.len() > 4096 {
        return Err("the header X-Options is too long".to_string());
    }
    // An unknown field is an error, not something to ignore, so the JSON is read with the
    // check for unknown fields on.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Strict {
        copies: Option<u32>,
        sides: Option<rusty_proto::options::PrintSides>,
        color: Option<rusty_proto::options::PrintColor>,
        media: Option<rusty_proto::options::PrintMedia>,
        orientation: Option<rusty_proto::options::PrintOrientation>,
        pages: Option<rusty_proto::options::PrintPages>,
    }
    let parsed: Strict = serde_json::from_str(text)
        .map_err(|e| format!("the header X-Options is not right: {e}"))?;

    let mut options = PrintOptions::default();
    if let Some(value) = parsed.copies {
        options.copies = value;
    }
    if let Some(value) = parsed.sides {
        options.sides = value;
    }
    if let Some(value) = parsed.color {
        options.color = value;
    }
    if let Some(value) = parsed.media {
        options.media = value;
    }
    if let Some(value) = parsed.orientation {
        options.orientation = value;
    }
    if let Some(value) = parsed.pages {
        options.pages = value;
    }
    Ok(options)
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

/// The number of seconds since 1970, right now.
pub fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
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
    fn older_print_options_default_to_all_pages_and_new_options_keep_page_selection() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "x-options",
            r#"{"copies":2,"sides":"simplex","color":"color","media":"a4","orientation":"portrait"}"#
                .parse()
                .unwrap(),
        );
        assert_eq!(
            options_from_header(&headers).unwrap().pages,
            rusty_proto::options::PrintPages::All
        );

        headers.insert("x-options", r#"{"pages":"even"}"#.parse().unwrap());
        assert_eq!(
            options_from_header(&headers).unwrap().pages,
            rusty_proto::options::PrintPages::Even
        );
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
