//! The API of the admin: the one the dashboard of the server uses.
//!
//! It lives in its own namespace, `/admin/api/`, and it is only reachable from `127.0.0.1`.
//! There is one admin on the machine, and there is no login, which is the choice BLUEPRINT
//! §5.1 made for v1.
//!
//! What it can do:
//!
//! - say what the machine is (the addresses of it, the version, the state),
//! - list the printers of the machine,
//! - make, change and delete the profiles,
//! - set and take away the PIN of a profile,
//! - list the paired clients and take a token away,
//! - show the queue of every profile, and the jobs of the last days.
//!
//! The rules of a profile are the ones of BLUEPRINT §5.3 and of `docs/GUI-DESIGN.md`:
//!
//! - the name of a profile cannot be the name of another profile, and the comparison is
//!   without the case,
//! - a printer cannot be the printer of two profiles,
//! - the PIN belongs to the profile, and it is never written down in plain text.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use rusqlite::Connection;

use rusty_proto::options::PrintOptions;

use crate::api::{now, ServerState};
use crate::auth;
use crate::backend::powershell;
use crate::backend::PrinterInfo;
use crate::db::{self, Profile};
use crate::queue::Queue;

/// The port of the admin API and of the dashboard.
///
/// It is a port of its own, so the admin API is not mixed up with the API of the clients,
/// and the dashboard is not mixed up with either.
pub const ADMIN_PORT: u16 = 47640;

// ---------------------------------------------------------------------------
// The shapes that go over the wire
// ---------------------------------------------------------------------------

/// What the admin API says about the machine.
#[derive(Debug, serde::Serialize)]
pub struct SystemInfo {
    /// The name of the machine.
    pub hostname: String,
    /// The addresses of the machine that a client can reach it on.
    pub addresses: Vec<String>,
    /// The address that is the one to give to a client: the first one that is not the
    /// loopback.
    pub primary_address: String,
    /// The port of the API of the clients.
    pub api_port: u16,
    /// The version of the server.
    pub version: String,
    /// The name of the server.
    pub name: String,
    /// The program that does the printing, and whether it is there.
    ///
    /// It is not there on a machine that is not Windows, and it can be missing there too,
    /// and then nothing can be printed. The dashboard says so.
    pub print_program: String,
    pub print_program_ready: bool,
}

/// What the admin API says about one printer of the machine.
#[derive(Debug, serde::Serialize)]
pub struct AdminPrinter {
    /// The name of the printer, as Windows reports it.
    pub name: String,
    /// The driver of the printer.
    pub driver: String,
    /// The port of the printer.
    pub port: String,
    /// Whether the printer is ready to take a job.
    pub online: bool,
    /// The name of the profile that uses this printer, when one does.
    ///
    /// A printer that is used by a profile cannot be used by another profile, so the
    /// dashboard has to say which one it is.
    pub used_by: Option<String>,
}

/// What the admin API says about one profile.
#[derive(Debug, serde::Serialize)]
pub struct AdminProfile {
    /// The identity of the profile.
    pub id: String,
    /// The name of the profile.
    pub name: String,
    /// The name of the Windows printer behind the profile.
    pub printer: String,
    /// Whether the profile is enabled.
    pub enabled: bool,
    /// Whether the profile has a PIN.
    pub has_pin: bool,
    /// The options that a job gets when the client asks for nothing in particular.
    pub defaults: PrintOptions,
    /// When the profile was made.
    pub created_at: String,
    /// The number of jobs that are waiting for this profile.
    pub waiting: usize,
}

/// What the admin API says about one client.
#[derive(Debug, serde::Serialize)]
pub struct AdminClient {
    /// The identity of the client.
    pub id: String,
    /// The name the client gave.
    pub name: String,
    /// When the client was seen the last time.
    pub last_seen: Option<String>,
    /// Whether the token was taken away.
    pub revoked: bool,
}

/// What the admin API says about one job.
#[derive(Debug, serde::Serialize)]
pub struct AdminJob {
    /// The number of the job.
    pub id: i64,
    /// The profile the job goes to.
    pub profile_id: String,
    /// The name of the profile, for the person to read.
    pub profile_name: String,
    /// The name of the document.
    pub doc_name: Option<String>,
    /// The state of the job: `queued`, `printing`, `done`, `failed` or `canceled`.
    pub state: String,
    /// Why the job is in this state.
    pub reason: Option<String>,
    /// The place of the job in the line of its profile.
    pub position: usize,
    /// When the job came.
    pub created_at: String,
}

/// The body of a new profile.
#[derive(Debug, serde::Deserialize)]
pub struct NewProfile {
    /// The name of the profile.
    pub name: String,
    /// The name of the Windows printer behind it.
    pub printer: String,
    /// The PIN of the profile, when it has one.
    #[serde(default)]
    pub pin: Option<String>,
    /// The options a job gets when the client asks for nothing in particular.
    #[serde(default)]
    pub defaults: Option<PrintOptions>,
}

/// The body of a change of a profile. Every field that is not there is left as it was.
#[derive(Debug, Default, serde::Deserialize)]
pub struct ProfileChange {
    /// The new name.
    #[serde(default)]
    pub name: Option<String>,
    /// The new printer.
    #[serde(default)]
    pub printer: Option<String>,
    /// Whether the profile is enabled.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// The new defaults.
    #[serde(default)]
    pub defaults: Option<PrintOptions>,
}

/// The body of a PIN of a profile.
#[derive(Debug, serde::Deserialize)]
pub struct PinBody {
    /// The PIN, or nothing to take the PIN away.
    #[serde(default)]
    pub pin: Option<String>,
}

// ---------------------------------------------------------------------------
// The router
// ---------------------------------------------------------------------------

/// Make the router of the admin API and of the dashboard.
///
/// The router is bound to `127.0.0.1` only. The caller is the one that has to make sure of
/// that, and the check is in `run_admin`.
pub fn router(state: Arc<ServerState>) -> Router {
    Router::new()
        // The dashboard.
        .route("/", get(index_page))
        .route("/index.html", get(index_page))
        .route("/app.js", get(app_js))
        .route("/style.css", get(style_css))
        .route("/manifest.webmanifest", get(manifest))
        .route("/sw.js", get(service_worker))
        // The API of the admin.
        .route("/admin/api/system", get(system))
        .route("/admin/api/server/stop", post(stop_service))
        .route("/admin/api/printers", get(printers))
        .route("/admin/api/profiles", get(list_profiles))
        .route("/admin/api/profiles", post(create_profile))
        .route("/admin/api/profiles/{id}", patch(change_profile))
        .route("/admin/api/profiles/{id}", delete(delete_profile))
        .route("/admin/api/profiles/{id}/pin", put(set_pin))
        .route("/admin/api/clients", get(list_clients))
        .route("/admin/api/clients/{id}", delete(revoke_client))
        .route("/admin/api/queue", get(all_queue))
        .route("/admin/api/queue/{profile_id}", get(one_queue))
        .route("/admin/api/jobs/{id}/cancel", post(cancel_job))
        .route("/admin/api/history", get(history))
        .with_state(state)
}

// ---------------------------------------------------------------------------
// The helpers
// ---------------------------------------------------------------------------

/// The name of the field that is wrong, out of the reason of the framework.
///
/// The reason of axum says things like "missing field `name`" or "invalid value: string
/// \"A4\", expected enum PrintMedia". The name of the field is in the first case, and in
/// the second case the name of the field is not there, so the name of the type of the
/// field is used instead.
fn field_of_the_reason(text: &str) -> Option<String> {
    // "missing field `name`" and "invalid type: string \"x\", expected a sequence".
    if let Some(rest) = text.split("missing field `").nth(1) {
        let name = rest.split('`').next().unwrap_or_default();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    // "defaults.media: unknown variant `F4`, expected one of `A4`, `a4`, ...": the path of
    // the field is at the front of the reason.
    if let Some((front, _)) = text.split_once(": ") {
        if !front.is_empty()
            && front
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            && front.contains('.')
        {
            return Some(front.to_string());
        }
    }
    // "invalid value: string \"A4\", expected enum PrintMedia": the name of the field is
    // not there, but the name of the type is, and it says which field it is about.
    if let Some(rest) = text.split("expected enum ").nth(1) {
        let name = rest.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
        if !name.is_empty() {
            // The reason of the framework says the name of the type, and the name of the
            // type is not the name of the field of the body. So the name is changed into
            // the name of the field, so a person knows what to change.
            return Some(field_of_the_type(name));
        }
    }
    None
}

/// The name of the field of the body, out of the name of the type.
///
/// The reason of the framework says "expected enum PrintMedia", and the field of the body
/// is called `media`.
fn field_of_the_type(name: &str) -> String {
    match name {
        "PrintMedia" => "media".to_string(),
        "PrintSides" => "sides".to_string(),
        "PrintColor" => "color".to_string(),
        "PrintOrientation" => "orientation".to_string(),
        "PrintOptions" => "defaults".to_string(),
        other => other.to_string(),
    }
}

/// Say what is wrong with the body of a request, in words.
///
/// The answer of the framework is short and technical: "missing field `printer`". A person
/// who is making a profile in the dashboard has to know which field to fill in, so the
/// reason is put in words here.
fn bad_body(rejection: &JsonRejection) -> String {
    match rejection {
        JsonRejection::JsonDataError(error) => {
            // The reason of axum is short and technical: "invalid value: string \"A4\",
            // expected enum PrintMedia". A person who is making a profile in the dashboard
            // has to know which field to change, so the reason is said in words here.
            let text = error.body_text();
            if let Some(field) = field_of_the_reason(&text) {
                format!("the field '{field}' cannot be read: {text}")
            } else {
                format!("the body cannot be read: {text}")
            }
        }
        JsonRejection::JsonSyntaxError(error) => {
            format!("the body is not JSON that can be read: {error}")
        }
        JsonRejection::MissingJsonContentType(error) => {
            format!("the body must say that it is JSON: {error}")
        }
        _ => format!("the body cannot be read: {rejection}"),
    }
}

/// The answer of the server when something is not right.
fn fail(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": message.into() }))).into_response()
}

/// The name of a profile, checked.
///
/// It has to be there, it cannot be longer than 64 characters, and it cannot have a control
/// character in it, because the name goes into a file of the client and into a path.
fn clean_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("the name of the profile cannot be empty".to_string());
    }
    if trimmed.chars().count() > 64 {
        return Err("the name of the profile cannot be longer than 64 characters".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("the name of the profile cannot have a control character in it".to_string());
    }
    Ok(trimmed.to_string())
}

/// The name of a printer, checked.
///
/// The name of a printer of Windows cannot be longer than 220 characters, and it cannot have
/// a control character in it.
fn clean_printer(printer: &str) -> Result<String, String> {
    let trimmed = printer.trim();
    if trimmed.is_empty() {
        return Err("the printer cannot be empty".to_string());
    }
    if trimmed.chars().count() > 220 {
        return Err("the name of the printer cannot be longer than 220 characters".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("the name of the printer cannot have a control character in it".to_string());
    }
    Ok(trimmed.to_string())
}

/// The PIN of a profile, checked and hashed.
///
/// It has to be 4 to 8 digits. The hash is what is written down; the PIN itself is never
/// written down.
fn hash_profile_pin(pin: &str) -> Result<String, String> {
    let trimmed = pin.trim();
    if trimmed.len() < 4 || trimmed.len() > 8 {
        return Err("the PIN has to be 4 to 8 characters long".to_string());
    }
    if !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err("the PIN can only have digits in it".to_string());
    }
    auth::hash_pin(trimmed).map_err(|e| e.to_string())
}

/// The name a profile gets when the name that was asked for is already taken.
///
/// The names are `Kasir`, `Kasir-1`, `Kasir-2` and so on, so a person who makes a profile
/// with a name that is already there gets one that works instead of an error. The suffix
/// counts up until there is a free name.
fn free_name(connection: &Connection, wanted: &str) -> String {
    free_name_except(connection, wanted, None)
}

/// The same, but the profile with the given id does not count, so a profile can keep its
/// own name when it is changed.
fn free_name_except(connection: &Connection, wanted: &str, except_id: Option<&str>) -> String {
    if profile_with_same_name(connection, wanted, except_id).is_none() {
        return wanted.to_string();
    }
    for number in 1..1000 {
        let candidate = format!("{wanted}-{number}");
        if profile_with_same_name(connection, &candidate, except_id).is_none() {
            return candidate;
        }
    }
    // A thousand names with the same suffix is not a thing that happens. If it does, the
    // name gets the number of the moment, so it is at least different from the others.
    format!("{wanted}-{}", crate::api::new_id())
}

/// Look for a profile with the same name, other than the one with the given id.
///
/// The comparison is without the case, because the names of the people are not always with
/// the same case in them.
fn profile_with_same_name(
    connection: &Connection,
    name: &str,
    except_id: Option<&str>,
) -> Option<Profile> {
    db::list_profiles(connection)
        .ok()?
        .into_iter()
        .find(|p| p.id != except_id.unwrap_or("") && p.name.eq_ignore_ascii_case(name))
}

/// Look for a profile with the same printer, other than the one with the given id.
fn profile_with_same_printer(
    connection: &Connection,
    printer: &str,
    except_id: Option<&str>,
) -> Option<Profile> {
    db::list_profiles(connection).ok()?.into_iter().find(|p| {
        p.id != except_id.unwrap_or("") && p.windows_printer.eq_ignore_ascii_case(printer)
    })
}

/// The number of jobs that are waiting for a profile.
fn waiting_of(connection: &Connection, profile_id: &str) -> usize {
    db::list_queued_jobs(connection, profile_id)
        .map(|jobs| jobs.len())
        .unwrap_or(0)
}

/// Make the shape of a profile.
fn admin_profile(connection: &Connection, profile: &Profile) -> AdminProfile {
    AdminProfile {
        id: profile.id.clone(),
        name: profile.name.clone(),
        printer: profile.windows_printer.clone(),
        enabled: profile.enabled,
        has_pin: profile.pin_hash.is_some(),
        defaults: profile.defaults.clone(),
        created_at: profile.created_at.clone(),
        waiting: waiting_of(connection, &profile.id),
    }
}

// ---------------------------------------------------------------------------
// The handlers
// ---------------------------------------------------------------------------

/// Say what the machine is.
async fn system(State(state): State<Arc<ServerState>>) -> Response {
    let addresses: Vec<String> = crate::config::local_addresses()
        .iter()
        .map(|a| a.to_string())
        .collect();
    // The address to give to a client is the first one that is not the loopback.
    let primary = addresses
        .iter()
        .find(|a| !a.starts_with("127.") && a.as_str() != "::1")
        .cloned()
        .unwrap_or_else(|| "127.0.0.1".to_string());

    // The program that does the printing is looked for, so the dashboard can say whether
    // the server is able to print at all.
    let (print_program, print_program_ready) = print_program_state();

    Json(SystemInfo {
        hostname: crate::config::hostname(),
        addresses,
        primary_address: primary,
        api_port: state.api_port,
        version: state.version.clone(),
        name: state.name.clone(),
        print_program,
        print_program_ready,
    })
    .into_response()
}

/// Ask a running Windows Service to stop gracefully.
async fn stop_service() -> Response {
    if crate::windows_service::request_stop() {
        Json(serde_json::json!({ "stopping": true })).into_response()
    } else {
        fail(
            StatusCode::CONFLICT,
            "the server is not running as a Windows Service",
        )
    }
}

/// Where the program that does the printing is, and whether it is there.
///
/// On a machine that is not Windows there is no such program, and the dashboard says so,
/// because nothing can be printed there anyway.
fn print_program_state() -> (String, bool) {
    #[cfg(windows)]
    {
        let backend = crate::backend::sumatra::SumatraBackend::with_default_path(Box::new(
            crate::backend::powershell::PowerShellPrinterLister,
        ));
        let path = backend.program().display().to_string();
        let ready = backend.program().exists();
        (path, ready)
    }
    // On a machine that is not Windows there is no SumatraPDF, but there is the fake
    // backend that writes the document into a folder, so there is nothing to warn about.
    #[cfg(not(windows))]
    {
        ("SumatraPDF.exe (not needed here)".to_string(), true)
    }
}

/// List the printers of the machine, and say which profile uses which one.
async fn printers(State(state): State<Arc<ServerState>>) -> Response {
    let profiles = {
        let db = state
            .db
            .lock()
            .expect("the lock of the database is not poisoned");
        db::list_profiles(&db).unwrap_or_default()
    };

    // The printers come from the print system of Windows. On a machine that is not Windows
    // there are none, and the dashboard says so instead of showing an empty list with no
    // reason.
    let list: Vec<PrinterInfo> = match powershell::list_printers() {
        Ok(list) => list,
        Err(error) => {
            return (
                StatusCode::OK,
                Json(serde_json::json!({
                    "printers": [],
                    "error": format!("the printers of the machine could not be read: {error}"),
                })),
            )
                .into_response()
        }
    };

    let out: Vec<AdminPrinter> = list
        .into_iter()
        .map(|p| {
            let used_by = profiles
                .iter()
                .find(|profile| profile.windows_printer.eq_ignore_ascii_case(&p.name))
                .map(|profile| profile.name.clone());
            AdminPrinter {
                name: p.name,
                driver: p.driver,
                port: p.port,
                online: p.online,
                used_by,
            }
        })
        .collect();

    Json(serde_json::json!({ "printers": out })).into_response()
}

/// List every profile, the disabled ones too.
async fn list_profiles(State(state): State<Arc<ServerState>>) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
    let profiles = db::list_profiles(&db).unwrap_or_default();
    let out: Vec<AdminProfile> = profiles.iter().map(|p| admin_profile(&db, p)).collect();
    Json(serde_json::json!({ "profiles": out })).into_response()
}

/// Make a profile.
async fn create_profile(
    State(state): State<Arc<ServerState>>,
    body: Result<Json<NewProfile>, JsonRejection>,
) -> Response {
    // The body of the dashboard has to be right. When it is not, the person has to be told
    // what is wrong with it, and not only that the body cannot be read.
    let body = match body {
        Ok(body) => body,
        Err(rejection) => return fail(StatusCode::UNPROCESSABLE_ENTITY, bad_body(&rejection)),
    };
    let name = match clean_name(&body.name) {
        Ok(name) => name,
        Err(why) => return fail(StatusCode::BAD_REQUEST, why),
    };
    let printer = match clean_printer(&body.printer) {
        Ok(printer) => printer,
        Err(why) => return fail(StatusCode::BAD_REQUEST, why),
    };
    let pin_hash = match body.pin.as_deref() {
        Some(pin) => match hash_profile_pin(pin) {
            Ok(hash) => Some(hash),
            Err(why) => return fail(StatusCode::BAD_REQUEST, why),
        },
        None => None,
    };

    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");

    // The name cannot be the name of another profile. When it is taken, the profile gets
    // the name with a number on the end: `Kasir`, `Kasir-1`, `Kasir-2` and so on.
    let name = free_name(&db, &name);

    // A printer cannot be the printer of two profiles.
    if let Some(other) = profile_with_same_printer(&db, &printer, None) {
        return fail(
            StatusCode::CONFLICT,
            format!(
                "the printer '{}' is already used by the profile '{}'. A profile cannot share a printer with another profile.",
                printer, other.name
            ),
        );
    }

    let profile = Profile {
        id: crate::api::new_id(),
        name,
        windows_printer: printer,
        enabled: true,
        defaults: body.defaults.clone().unwrap_or_default(),
        created_at: now(),
        pin_hash,
    };

    if let Err(error) = db::insert_profile(&db, &profile) {
        return fail(
            StatusCode::CONFLICT,
            format!("the profile could not be made: {error}"),
        );
    }
    let _ = db::audit(
        &db,
        &now(),
        "admin",
        "profile.add",
        &format!(
            "the profile '{}' for '{}'",
            profile.name, profile.windows_printer
        ),
    );

    let out = admin_profile(&db, &profile);
    (StatusCode::CREATED, Json(out)).into_response()
}

/// Change a profile: the name, the printer, the state, or the defaults.
async fn change_profile(
    State(state): State<Arc<ServerState>>,
    AxumPath(id): AxumPath<String>,
    body: Json<ProfileChange>,
) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");

    let Some(mut profile) = db::get_profile(&db, &id).ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "there is no profile with that id");
    };

    if let Some(name) = body.name.as_deref() {
        let name = match clean_name(name) {
            Ok(name) => name,
            Err(why) => return fail(StatusCode::BAD_REQUEST, why),
        };
        // The name of another profile cannot be taken. When it is, the profile gets the
        // name with a number on the end.
        let name = free_name_except(&db, &name, Some(&id));
        profile.name = name;
    }

    if let Some(printer) = body.printer.as_deref() {
        let printer = match clean_printer(printer) {
            Ok(printer) => printer,
            Err(why) => return fail(StatusCode::BAD_REQUEST, why),
        };
        if let Some(other) = profile_with_same_printer(&db, &printer, Some(&id)) {
            return fail(
                StatusCode::CONFLICT,
                format!(
                    "the printer '{}' is already used by the profile '{}'. A profile cannot share a printer with another profile.",
                    printer, other.name
                ),
            );
        }
        profile.windows_printer = printer;
    }

    if let Some(enabled) = body.enabled {
        profile.enabled = enabled;
    }
    if let Some(defaults) = body.defaults.clone() {
        profile.defaults = defaults;
    }

    if let Err(error) = db::update_profile(&db, &profile) {
        return fail(
            StatusCode::CONFLICT,
            format!("the profile could not be changed: {error}"),
        );
    }
    let _ = db::audit(
        &db,
        &now(),
        "admin",
        "profile.change",
        &format!("the profile '{}'", profile.name),
    );

    let out = admin_profile(&db, &profile);
    Json(out).into_response()
}

/// Delete a profile.
async fn delete_profile(
    State(state): State<Arc<ServerState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");

    let Some(profile) = db::get_profile(&db, &id).ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "there is no profile with that id");
    };

    if let Err(error) = db::delete_profile(&db, &id) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the profile could not be deleted: {error}"),
        );
    }
    let _ = db::audit(
        &db,
        &now(),
        "admin",
        "profile.delete",
        &format!("the profile '{}'", profile.name),
    );

    Json(serde_json::json!({ "deleted": profile.id })).into_response()
}

/// Set the PIN of a profile, or take it away.
async fn set_pin(
    State(state): State<Arc<ServerState>>,
    AxumPath(id): AxumPath<String>,
    body: Json<PinBody>,
) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");

    let Some(mut profile) = db::get_profile(&db, &id).ok().flatten() else {
        return fail(StatusCode::NOT_FOUND, "there is no profile with that id");
    };

    profile.pin_hash = match body.pin.as_deref() {
        Some(pin) => match hash_profile_pin(pin) {
            Ok(hash) => Some(hash),
            Err(why) => return fail(StatusCode::BAD_REQUEST, why),
        },
        None => None,
    };

    if let Err(error) = db::update_profile(&db, &profile) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the PIN could not be changed: {error}"),
        );
    }
    let _ = db::audit(
        &db,
        &now(),
        "admin",
        "profile.pin",
        &format!(
            "the profile '{}' has a PIN: {}",
            profile.name,
            profile.pin_hash.is_some()
        ),
    );

    Json(serde_json::json!({ "has_pin": profile.pin_hash.is_some() })).into_response()
}

/// List the paired clients.
async fn list_clients(State(state): State<Arc<ServerState>>) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
    let clients = db::list_clients(&db).unwrap_or_default();
    let out: Vec<AdminClient> = clients
        .into_iter()
        .map(|c| AdminClient {
            id: c.id,
            name: c.name,
            last_seen: c.last_seen,
            revoked: c.revoked,
        })
        .collect();
    Json(serde_json::json!({ "clients": out })).into_response()
}

/// Take the token of a client away.
async fn revoke_client(
    State(state): State<Arc<ServerState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
    match db::revoke_client(&db, &id) {
        Ok(()) => {
            let _ = db::audit(&db, &now(), "admin", "client.revoke", &id);
            Json(serde_json::json!({ "revoked": id })).into_response()
        }
        Err(error) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the token could not be taken away: {error}"),
        ),
    }
}

/// The queue of every profile.
async fn all_queue(State(state): State<Arc<ServerState>>) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
    let profiles = db::list_profiles(&db).unwrap_or_default();
    let mut out = Vec::new();
    for profile in &profiles {
        out.push(serde_json::json!({
            "profile_id": profile.id,
            "profile_name": profile.name,
            "jobs": queue_of(&db, &profile.id, &profile.name),
        }));
    }
    Json(serde_json::json!({ "queues": out })).into_response()
}

/// The queue of one profile.
async fn one_queue(
    State(state): State<Arc<ServerState>>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
    let name = db::get_profile(&db, &profile_id)
        .ok()
        .flatten()
        .map(|p| p.name)
        .unwrap_or_else(|| profile_id.clone());
    Json(serde_json::json!({
        "profile_id": profile_id,
        "profile_name": name,
        "jobs": queue_of(&db, &profile_id, &name),
    }))
    .into_response()
}

/// The jobs of a profile that are not done yet.
fn queue_of(connection: &Connection, profile_id: &str, profile_name: &str) -> Vec<AdminJob> {
    let mut jobs = Vec::new();
    let Ok(list) = db::list_queued_jobs(connection, profile_id) else {
        return jobs;
    };
    for job in list {
        let position = db::job_position(connection, job.id).unwrap_or(0);
        jobs.push(AdminJob {
            id: job.id,
            profile_id: job.profile_id.clone(),
            profile_name: profile_name.to_string(),
            doc_name: job.doc_name.clone(),
            state: job.state.clone(),
            reason: job.reason.clone(),
            position,
            created_at: job.created_at.clone(),
        });
    }
    jobs
}

/// Cancel a job.
async fn cancel_job(
    State(state): State<Arc<ServerState>>,
    AxumPath(id): AxumPath<i64>,
) -> Response {
    let queue: &Arc<Queue> = &state.queue;
    match queue.cancel(id) {
        Ok(true) => Json(serde_json::json!({ "canceled": id })).into_response(),
        Ok(false) => fail(
            StatusCode::CONFLICT,
            "the job is already done, and it cannot be taken away",
        ),
        Err(error) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the job could not be taken away: {error}"),
        ),
    }
}

/// The jobs of the last days.
async fn history(State(state): State<Arc<ServerState>>) -> Response {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
    let profiles = db::list_profiles(&db).unwrap_or_default();
    let jobs = db::list_finished_jobs_older_than(&db, 0).unwrap_or_default();
    let out: Vec<AdminJob> = jobs
        .into_iter()
        .map(|job| {
            let profile_name = profiles
                .iter()
                .find(|p| p.id == job.profile_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| job.profile_id.clone());
            AdminJob {
                id: job.id,
                profile_id: job.profile_id.clone(),
                profile_name,
                doc_name: job.doc_name.clone(),
                state: job.state.clone(),
                reason: job.reason.clone(),
                position: 0,
                created_at: job.created_at.clone(),
            }
        })
        .collect();
    Json(serde_json::json!({ "jobs": out })).into_response()
}

// ---------------------------------------------------------------------------
// The files of the dashboard
// ---------------------------------------------------------------------------

/// The page of the dashboard.
async fn index_page() -> Response {
    Html(INDEX_HTML).into_response()
}

/// The script of the dashboard.
async fn app_js() -> Response {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        APP_JS,
    )
        .into_response()
}

/// The style of the dashboard.
async fn style_css() -> Response {
    (
        [(axum::http::header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLE_CSS,
    )
        .into_response()
}

/// The manifest of the page, so it can go on the home screen of a phone.
async fn manifest() -> Response {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "application/manifest+json; charset=utf-8",
        )],
        MANIFEST,
    )
        .into_response()
}

/// The service worker of the page.
async fn service_worker() -> Response {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        SERVICE_WORKER,
    )
        .into_response()
}

/// The page of the dashboard.
///
/// The files are in the crate and not in the folder of the program, so there is nothing to
/// install and nothing to lose: the page is inside the binary.
const INDEX_HTML: &str = include_str!("../admin-ui/index.html");
const APP_JS: &str = include_str!("../admin-ui/app.js");
const STYLE_CSS: &str = include_str!("../admin-ui/style.css");
const MANIFEST: &str = include_str!("../admin-ui/manifest.webmanifest");
const SERVICE_WORKER: &str = include_str!("../admin-ui/sw.js");
