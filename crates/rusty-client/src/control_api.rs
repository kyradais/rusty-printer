//! The API of the control of the client: the thing the dashboard of the client uses.
//!
//! It lives in its own namespace, `/control/api/`, and it is only reachable from
//! `127.0.0.1`. There is one person at the machine of the client, and there is no login.
//!
//! What it can do:
//!
//! - say what the machine is,
//! - keep a server and its token,
//! - scan a server and say what it is and what profiles it has,
//! - install the printer of a profile, and take it away,
//! - say which printers are installed, and the state of their line on the server.
//!
//! The rules are the ones of `docs/GUI-DESIGN.md`:
//!
//! - a server that is not there gives a clear answer, and the scan never hangs,
//! - a server that is there without a profile gives a clear answer too,
//! - a profile that is turned off on the server cannot be installed, and it says why,
//! - the PIN belongs to the profile, and it is asked for when the profile is installed,
//! - the printer of a profile is named `[IP]-[ProfileName]-Rusty`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rusty_proto::options::PrintOptions;

use crate::config::{local_hostname, Config, ProfilePin, ServerEntry};
use crate::installed::{self, Installed};
use crate::installer;

/// The port of the control API and of the dashboard of the client.
///
/// It is a port of its own, so it is not mixed up with the API of the servers.
pub const CONTROL_PORT: u16 = 47641;

/// How long the scan of a server waits before it gives up.
///
/// The scan never hangs. A server that is not there says so in a few seconds.
pub const SCAN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(6);

/// The state of the control of the client.
pub struct ControlState {
    /// The folder of the configuration of the client.
    pub config_path: PathBuf,
    /// The folder of the spool of the client.
    pub spool_root: PathBuf,
    /// The file of the printers that are installed.
    pub installed_path: PathBuf,
    /// The lock of the configuration, so two calls do not write it at the same time.
    pub config: Mutex<Config>,
    /// The line of the profiles that are installed, as it was the last time it was asked
    /// for.
    ///
    /// The tray shows the line of the profiles, and the tray is not waiting for the network.
    /// So the line is asked for in the background and put here, and the tray reads it from
    /// here. That way the icon of the tray never freezes.
    pub queues: Mutex<Vec<QueueInfo>>,
}

/// The line of one profile on the server.
#[derive(Debug, Clone)]
pub struct QueueInfo {
    /// The identity of the profile.
    pub profile_id: String,
    /// The name of the profile.
    pub profile_name: String,
    /// The name of the printer on this machine.
    pub printer_name: String,
    /// Whether the profile is turned on on the server.
    ///
    /// A profile that is turned off cannot be used to print, and the person sees that.
    pub enabled: bool,
    /// How many documents are waiting for the profile on the server.
    pub waiting: usize,
}

impl ControlState {
    /// A state of the control, with the paths of the client.
    pub fn new(config_path: PathBuf, spool_root: PathBuf, installed_path: PathBuf) -> Self {
        let config = crate::config::load(&config_path).unwrap_or_default();
        Self {
            config_path,
            spool_root,
            installed_path,
            config: Mutex::new(config),
            queues: Mutex::new(Vec::new()),
        }
    }

    /// The configuration, as it is on the disk.
    pub fn read_config(&self) -> Config {
        crate::config::load(&self.config_path).unwrap_or_default()
    }

    /// The configuration, written to the disk.
    fn write_config(&self, config: &Config) -> Result<(), String> {
        crate::config::save(&self.config_path, config)
    }
}

/// Make the router of the control API and of the dashboard of the client.
pub fn router(state: Arc<ControlState>) -> Router {
    Router::new()
        // The dashboard.
        .route("/", get(index_page))
        .route("/index.html", get(index_page))
        .route("/app.js", get(app_js))
        .route("/style.css", get(style_css))
        .route("/manifest.webmanifest", get(manifest))
        .route("/sw.js", get(service_worker))
        // The API of the control.
        .route("/control/api/system", get(system))
        .route("/control/api/servers", get(list_servers))
        .route("/control/api/servers", post(add_server))
        .route("/control/api/servers/{name}", delete(remove_server))
        .route("/control/api/servers/scan", post(scan_server))
        .route(
            "/control/api/profiles/{server}/{profile_id}/install",
            post(install_profile),
        )
        .route(
            "/control/api/profiles/{server}/{profile_id}/remove",
            post(remove_profile),
        )
        .route(
            "/control/api/installed/{profile_id}/remove",
            post(remove_installed),
        )
        .route("/control/api/installed", get(list_installed))
        .route(
            "/control/api/installed/{profile_id}/options",
            get(installed_options).put(update_installed_options),
        )
        .route("/control/api/waiting", get(list_waiting))
        .route(
            "/control/api/installed/{profile_id}/properties",
            post(open_properties),
        )
        .route(
            "/control/api/installed/{profile_id}/queue",
            get(installed_queue),
        )
        .with_state(state)
}

/// The answer of the control when something is not right.
fn fail(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(serde_json::json!({ "error": message.into() })),
    )
        .into_response()
}

/// Say what the machine is.
async fn system(State(state): State<Arc<ControlState>>) -> Response {
    let config = state.read_config();
    let installed = installed::load(&state.installed_path).unwrap_or_default();
    Json(serde_json::json!({
        "hostname": local_hostname(),
        "version": env!("CARGO_PKG_VERSION"),
        "servers": config.servers.len(),
        "installed": installed.printers.len(),
    }))
    .into_response()
}

/// The servers the client knows.
async fn list_servers(State(state): State<Arc<ControlState>>) -> Response {
    let config = state.read_config();
    let out: Vec<serde_json::Value> = config
        .servers
        .iter()
        .map(|entry| {
            serde_json::json!({
                "name": entry.name,
                "address": entry.address,
                "paired": entry.is_paired(),
                "server_id": entry.server_id,
            })
        })
        .collect();
    Json(serde_json::json!({ "servers": out })).into_response()
}

/// Keep a server, and pair with it.
///
/// The pairing does not need a PIN of the server any more (D2): the PIN belongs to the
/// profile, and it is asked for when the profile is installed.
async fn add_server(
    State(state): State<Arc<ControlState>>,
    Json(body): Json<AddServer>,
) -> Response {
    let address = body.address.trim().to_string();
    if address.is_empty() {
        return fail(StatusCode::BAD_REQUEST, "the address of the server is needed");
    }
    let name = if body.name.trim().is_empty() {
        // A name that is not there yet gets one, so the person does not have to think of
        // one. The address is what the name is made of.
        let (host, _) = crate::commands_s07::split_address(&address);
        host.replace(['.', ':'], "-")
    } else {
        body.name.trim().to_string()
    };

    let (host, port) = crate::commands_s07::split_address(&address);

    // The scan of the server comes first. A server that is not there is said so at once, and
    // it is not written down.
    let client_name = local_hostname();
    let paired = match crate::pairing::pair(&host, port, "", &client_name).await {
        Ok(paired) => paired,
        Err(error) => {
            return fail(
                StatusCode::BAD_GATEWAY,
                format!("the server '{address}' cannot be reached: {error}"),
            )
        }
    };

    let mut config = state.read_config();
    let entry = ServerEntry {
        name: name.clone(),
        address: address.clone(),
        fingerprint: paired.fingerprint.clone(),
        token: paired.token.clone(),
        server_id: paired.server_id.clone(),
    };
    config.put(entry);
    if config.default_server.is_empty() {
        config.default_server = name.clone();
    }
    if let Err(error) = state.write_config(&config) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the server cannot be written down: {error}"),
        );
    }

    Json(serde_json::json!({
        "name": name,
        "address": address,
        "paired": true,
        "server_id": paired.server_id,
    }))
    .into_response()
}

/// The body of a new server.
#[derive(Debug, serde::Deserialize)]
pub struct AddServer {
    /// The name the client calls the server by.
    #[serde(default)]
    pub name: String,
    /// The address of the server.
    pub address: String,
}

/// Take a server out of the list of the client.
///
/// The printers that were installed from that server are left alone: they belong to the
/// person, and they are taken away with the button of their own.
async fn remove_server(
    State(state): State<Arc<ControlState>>,
    AxumPath(name): AxumPath<String>,
) -> Response {
    let mut config = state.read_config();
    let before = config.servers.len();
    config.servers.retain(|entry| entry.name != name);
    // The PINs of the profiles of that server go with it.
    config.pins.retain(|pin| pin.server != name);
    if config.default_server == name {
        config.default_server = config
            .servers
            .first()
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
    }
    if config.servers.len() == before {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no server called '{name}'"),
        );
    }
    if let Err(error) = state.write_config(&config) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the server cannot be taken away: {error}"),
        );
    }
    Json(serde_json::json!({ "removed": name })).into_response()
}

/// What a scan of a server found.
#[derive(Debug, serde::Serialize)]
pub struct ScanResult {
    /// The name of the server in the list of the client.
    pub name: String,
    /// The address that was scanned.
    pub address: String,
    /// Whether the server answered.
    pub reachable: bool,
    /// The name the server gives itself.
    pub server_name: Option<String>,
    /// The profiles of the server.
    pub profiles: Vec<ScanProfile>,
    /// The text to show the person.
    ///
    /// It says what to do, not only what is: a server that is not there says how to check
    /// it, and a server without a profile says who to ask.
    pub message: String,
}

/// One profile of a server, as the scan found it.
#[derive(Debug, serde::Serialize)]
pub struct ScanProfile {
    /// The identity of the profile.
    pub id: String,
    /// The name of the profile.
    pub name: String,
    /// The printer of the server behind the profile.
    pub printer_name: String,
    /// Whether the profile has a PIN.
    pub has_pin: bool,
    /// Whether the profile is turned on.
    pub enabled: bool,
    /// Whether the profile is already installed on this machine.
    pub installed: bool,
    /// Why the profile cannot be installed, when it cannot.
    pub blocked: Option<String>,
}

/// Scan a server and say what it is.
///
/// There are three answers, and each one says what to do:
///
/// - the server is not there,
/// - the server is there, but there is no profile yet,
/// - the server is there and the profiles are listed.
async fn scan_server(
    State(state): State<Arc<ControlState>>,
    Json(body): Json<ScanBody>,
) -> Response {
    let address = body.address.trim().to_string();
    if address.is_empty() {
        return fail(StatusCode::BAD_REQUEST, "the address of the server is needed");
    }
    let name = if body.name.trim().is_empty() {
        let (host, _) = crate::commands_s07::split_address(&address);
        host.replace(['.', ':'], "-")
    } else {
        body.name.trim().to_string()
    };

    let (host, port) = crate::commands_s07::split_address(&address);
    let known = state
        .read_config()
        .servers
        .into_iter()
        .find(|entry| entry.name == name);

    // The scan never hangs. The call is stopped after a short while, and the person is told
    // that the server is not answering.
    let scan = tokio::time::timeout(
        SCAN_TIMEOUT,
        scan_one(&name, &address, &host, port, known.as_ref(), &state.installed_path),
    )
    .await;

    let Ok((result, entry)) = scan else {
        return Json(serde_json::json!({
            "name": name,
            "address": address,
            "reachable": false,
            "server_name": null,
            "profiles": [],
            "message": "The server is not answering. Check: (1) is `rusty-server.exe` running on that machine? (2) is the address right? (3) is the port 47631 open in the firewall?",
        }))
        .into_response();
    };

    // The server is written down when it is paired with, so it is in the list of the
    // client, and the list is not empty after a refresh. Without this, the person scanned
    // a server, the profiles showed up, and then they were gone after a refresh.
    if let Some(entry) = entry {
        let mut config = state.read_config();
        config.put(entry);
        if config.default_server.is_empty() {
            config.default_server = result.name.clone();
        }
        if let Err(error) = state.write_config(&config) {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("the server cannot be written down: {error}"),
            );
        }
    }

    Json(serde_json::json!(result)).into_response()
}

/// The body of a scan.
#[derive(Debug, serde::Deserialize)]
pub struct ScanBody {
    /// The name of the server in the list of the client.
    #[serde(default)]
    pub name: String,
    /// The address of the server.
    pub address: String,
}

/// Do the scan of one server.
async fn scan_one(
    name: &str,
    address: &str,
    host: &str,
    port: u16,
    known: Option<&ServerEntry>,
    installed_path: &Path,
) -> (ScanResult, Option<ServerEntry>) {
    // A server that the client knows and that is paired with is asked with the certificate
    // that is pinned. A server that is not known yet, or that is known but not paired yet,
    // is asked what it is and is paired with.
    //
    // The entry of the server is given back, so the caller can write it down. Without that,
    // the server is nowhere in the list of the client, and the list is empty after a
    // refresh, and the person thinks nothing happened.
    let mut entry_out: Option<ServerEntry> = known.cloned();

    let profiles = match known {
        Some(entry) if entry.is_paired() => {
            let client = crate::api_client::ApiClient::new(
                host,
                port,
                entry.fingerprint.clone(),
            )
            .with_token(entry.token.clone());
            match crate::commands_s07::profiles_of(&client).await {
                Ok(list) => list,
                Err(error) => {
                    return (
                        ScanResult {
                            name: name.to_string(),
                            address: address.to_string(),
                            reachable: false,
                            server_name: None,
                            profiles: Vec::new(),
                            message: format!(
                                "The server is not answering. Check: (1) is `rusty-server.exe` running on that machine? (2) is the address right? (3) is the port 47631 open in the firewall?\n\n({error})"
                            ),
                        },
                        entry_out,
                    );
                }
            }
        }
        _ => {
            // The server is not known yet, so it is asked what it is, and it is paired with.
            match crate::pairing::pair(host, port, "", &local_hostname()).await {
                Ok(paired) => {
                    let client = crate::api_client::ApiClient::new(
                        host,
                        port,
                        paired.fingerprint.clone(),
                    )
                    .with_token(paired.token.clone());

                    // The server is paired, so it is written down even when the profiles
                    // cannot be read. Then the server is in the list, and the person can try
                    // again later.
                    entry_out = Some(ServerEntry {
                        name: name.to_string(),
                        address: address.to_string(),
                        fingerprint: paired.fingerprint.clone(),
                        token: paired.token.clone(),
                        server_id: paired.server_id.clone(),
                    });

                    match crate::commands_s07::profiles_of(&client).await {
                        Ok(list) => list,
                        Err(error) => {
                            return (
                                ScanResult {
                                    name: name.to_string(),
                                    address: address.to_string(),
                                    reachable: false,
                                    server_name: Some(paired.name),
                                    profiles: Vec::new(),
                                    message: format!(
                                        "The server is running, but the profiles cannot be read.\n\n({error})"
                                    ),
                                },
                                entry_out,
                            );
                        }
                    }
                }
                Err(error) => {
                    return (
                        ScanResult {
                            name: name.to_string(),
                            address: address.to_string(),
                            reachable: false,
                            server_name: None,
                            profiles: Vec::new(),
                            message: format!(
                                "The server is not answering. Check: (1) is `rusty-server.exe` running on that machine? (2) is the address right? (3) is the port 47631 open in the firewall?\n\n({error})"
                            ),
                        },
                        None,
                    );
                }
            }
        }
    };

    let installed_list = installed::load(installed_path).unwrap_or_default();
    let out: Vec<ScanProfile> = profiles
        .iter()
        .map(|profile| {
            let is_installed = installed_list.of_profile(&profile.id).is_some();
            let blocked = if !profile.enabled {
                Some(
                    "This profile is turned off on the server. It cannot be installed until the admin of the server turns it on."
                        .to_string(),
                )
            } else {
                None
            };
            ScanProfile {
                id: profile.id.clone(),
                name: profile.name.clone(),
                printer_name: profile.printer_name.clone(),
                has_pin: profile.has_pin,
                enabled: profile.enabled,
                installed: is_installed,
                blocked,
            }
        })
        .collect();

    let message = if out.is_empty() {
        "The server is running, but there is no profile yet. Ask the admin of the server to make one."
            .to_string()
    } else {
        format!(
            "{} profile(s) are there. Choose one to install it.",
            out.len()
        )
    };

    (
        ScanResult {
            name: name.to_string(),
            address: address.to_string(),
            reachable: true,
            server_name: None,
            profiles: out,
            message,
        },
        entry_out,
    )
}

/// Install the printer of a profile.
///
/// The PIN of the profile is asked for in the body, and it is checked against the server
/// before the printer is made.
async fn install_profile(
    State(state): State<Arc<ControlState>>,
    AxumPath((server, profile_id)): AxumPath<(String, String)>,
    Json(body): Json<InstallBody>,
) -> Response {
    let config = state.read_config();
    let Some(entry) = config.server(&server) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no server called '{server}'"),
        );
    };
    let (host, port) = crate::commands_s07::split_address(&entry.address);
    let client = crate::api_client::ApiClient::new(host, port, entry.fingerprint.clone())
        .with_token(entry.token.clone());

    let profiles = match crate::commands_s07::profiles_of(&client).await {
        Ok(list) => list,
        Err(error) => {
            return fail(
                StatusCode::BAD_GATEWAY,
                format!("the profiles of the server cannot be read: {error}"),
            )
        }
    };
    let Some(profile) = profiles.iter().find(|p| p.id == profile_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("the server has no profile '{profile_id}'"),
        );
    };

    // A profile that is turned off cannot be installed (D1).
    if !profile.enabled {
        return fail(
            StatusCode::CONFLICT,
            format!(
                "the profile '{}' is turned off on the server. It cannot be installed until the admin of the server turns it on.",
                profile.name
            ),
        );
    }

    // The PIN of the profile is checked against the server before the printer is made, so a
    // wrong PIN is said at once (D2).
    if profile.has_pin {
        let pin = body.pin.trim();
        if pin.is_empty() {
            return fail(
                StatusCode::BAD_REQUEST,
                format!("the profile '{}' has a PIN. Give it.", profile.name),
            );
        }
        let ok = match crate::commands_s07::check_profile_pin(&client, &profile.id, pin).await {
            Ok(ok) => ok,
            Err(error) => return fail(StatusCode::BAD_GATEWAY, error),
        };
        if !ok {
            return fail(
                StatusCode::UNAUTHORIZED,
                format!("the PIN of the profile '{}' is wrong.", profile.name),
            );
        }
        // The PIN is written down, so the service can send it with every job.
        let mut config = state.read_config();
        config.put_pin(ProfilePin::new(&server, &profile.id, pin));
        if let Err(error) = state.write_config(&config) {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("the PIN cannot be written down: {error}"),
            );
        }
    }

    // The name of the printer is `[IP]-[ProfileName]-Rusty`, and it gets a number on the
    // end when that name is taken already.
    let taken: Vec<String> = installer::list()
        .map(|printers| printers.into_iter().map(|p| p.name).collect())
        .unwrap_or_default();
    let ip = crate::commands_s07::host_of(&entry.address);
    let printer_name = crate::commands_s07::printer_name_for(&ip, &profile.name, &taken);

    let made =
        match installer::install(&state.spool_root, &profile.id, &profile.name, &printer_name) {
            Ok(made) => made,
            Err(error) => {
                return fail(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("the printer cannot be installed: {error}"),
                )
            }
        };

    let mut list = match installed::load(&state.installed_path) {
        Ok(list) => list,
        Err(error) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("the installed-printer list cannot be read: {error}"),
            )
        }
    };
    list.put(
        installed::InstalledEntry::new(&profile.id, &profile.name, &made.name, &made.port)
            .on_server(&server)
            .with_options(profile.defaults),
    );
    if let Err(error) = installed::save(&state.installed_path, &list) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the list of the printers cannot be written down: {error}"),
        );
    }

    Json(serde_json::json!({
        "installed": true,
        "printer_name": made.name,
        "port": made.port,
        "profile_id": profile.id,
        "profile_name": profile.name,
    }))
    .into_response()
}

/// The body of an installation.
#[derive(Debug, serde::Deserialize)]
pub struct InstallBody {
    /// The PIN of the profile, when it has one.
    #[serde(default)]
    pub pin: String,
}

/// Take the printer of an installed profile away.
///
/// The name of the server is not needed here: the profile of a printer that is installed is
/// on one server only, and the printer is found by the identity of the profile. The route
/// without a server in it is here because the dashboard knows the printer and not the
/// server, and a route that wants a server that is not known does not work.
async fn remove_installed(
    State(state): State<Arc<ControlState>>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    remove_profile_inner(state, &profile_id).await
}

/// Take the printer of a profile away.
///
/// The printer and its port are taken away by their exact name and their exact path, so the
/// printers of the person are never touched.
async fn remove_profile(
    State(state): State<Arc<ControlState>>,
    AxumPath((_server, profile_id)): AxumPath<(String, String)>,
) -> Response {
    remove_profile_inner(state, &profile_id).await
}

/// The work of taking the printer of a profile away.
async fn remove_profile_inner(state: Arc<ControlState>, profile_id: &str) -> Response {
    let profile_id = profile_id.to_string();
    let mut list = installed::load(&state.installed_path).unwrap_or_default();
    let Some(entry) = list.of_profile(&profile_id).cloned() else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no printer of the profile '{profile_id}' on this machine"),
        );
    };

    if let Err(error) = installer::remove(&entry.printer_name, &entry.port_path) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the printer cannot be taken away: {error}"),
        );
    }
    list.remove(&profile_id);
    if let Err(error) = installed::save(&state.installed_path, &list) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the list of the printers cannot be written down: {error}"),
        );
    }

    // The PIN of the profile goes with it.
    let mut config = state.read_config();
    config.pins.retain(|pin| pin.profile_id != profile_id);
    let _ = state.write_config(&config);

    Json(serde_json::json!({ "removed": profile_id })).into_response()
}

/// The documents that are waiting to be sent to the servers.
///
/// The person wants to know that a document that was printed is on its way, and not
/// lost. The watcher takes the document out of the port and puts it in the folder of the
/// profile, and it stays there until the server has it.
async fn list_waiting(State(state): State<Arc<ControlState>>) -> Response {
    let list = installed::load(&state.installed_path).unwrap_or_default();
    let mut out: Vec<serde_json::Value> = Vec::new();
    for entry in &list.printers {
        let dir = crate::spool::profile_dir(&state.spool_root, &entry.profile_id);
        let mut documents: Vec<String> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for file in entries.flatten() {
                let name = file.file_name().to_string_lossy().to_string();
                if name.starts_with("job-") && name.ends_with(".pdf") {
                    documents.push(name);
                }
            }
        }
        documents.sort();
        if documents.is_empty() {
            continue;
        }
        out.push(serde_json::json!({
            "profile_id": entry.profile_id,
            "profile_name": entry.profile_name,
            "printer_name": entry.printer_name,
            "waiting": documents.len(),
            "documents": documents,
        }));
    }
    Json(serde_json::json!({ "waiting": out })).into_response()
}

/// The printers that are installed on this machine.
async fn list_installed(State(state): State<Arc<ControlState>>) -> Response {
    let list: Installed = match installed::load(&state.installed_path) {
        Ok(list) => list,
        Err(error) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("the installed-printer list cannot be read: {error}"),
            )
        }
    };
    let config = state.read_config();

    let out: Vec<serde_json::Value> = list
        .printers
        .iter()
        .map(|entry| {
            serde_json::json!({
                "profile_id": entry.profile_id,
                "profile_name": entry.profile_name,
                "printer_name": entry.printer_name,
                "port": entry.port_path,
            })
        })
        .collect();

    Json(serde_json::json!({
        "printers": out,
        "servers": config.servers.len(),
    }))
    .into_response()
}

/// The saved print defaults of an installed profile, or the server defaults for a legacy entry.
async fn installed_options(
    State(state): State<Arc<ControlState>>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    let list = match installed::load(&state.installed_path) {
        Ok(list) => list,
        Err(error) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("the installed-printer list cannot be read: {error}"),
            )
        }
    };
    let Some(entry) = list.of_profile(&profile_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no printer of the profile '{profile_id}' on this machine"),
        );
    };
    if let Some(options) = entry.options {
        return Json(serde_json::json!({ "options": options, "source": "client" })).into_response();
    }

    match server_defaults_for(&state, entry).await {
        Ok(options) => {
            Json(serde_json::json!({ "options": options, "source": "server" })).into_response()
        }
        Err(error) => fail(StatusCode::BAD_GATEWAY, error),
    }
}

/// Save managed print defaults for one installed profile.
async fn update_installed_options(
    State(state): State<Arc<ControlState>>,
    AxumPath(profile_id): AxumPath<String>,
    Json(body): Json<PrintOptions>,
) -> Response {
    if let Err(error) = body.validate() {
        return fail(StatusCode::BAD_REQUEST, error);
    }
    let mut list = match installed::load(&state.installed_path) {
        Ok(list) => list,
        Err(error) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("the installed-printer list cannot be read: {error}"),
            )
        }
    };
    let Some(entry) = list.of_profile_mut(&profile_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no printer of the profile '{profile_id}' on this machine"),
        );
    };
    entry.options = Some(body);
    if let Err(error) = installed::save(&state.installed_path, &list) {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the print properties cannot be saved: {error}"),
        );
    }
    Json(serde_json::json!({ "saved": true, "options": body })).into_response()
}

/// Read the initial defaults from the server for a printer installed by an older client.
async fn server_defaults_for(
    state: &ControlState,
    entry: &installed::InstalledEntry,
) -> Result<PrintOptions, String> {
    let config = state.read_config();
    let server_name = if entry.server.is_empty() {
        config
            .servers
            .first()
            .map(|server| server.name.as_str())
            .unwrap_or_default()
    } else {
        &entry.server
    };
    let server = config
        .server(server_name)
        .ok_or_else(|| "the server for this printer is not configured".to_string())?;
    let Some(client) = crate::commands_s07::client_of(server) else {
        return Err("the server address is not valid".to_string());
    };
    let profiles = crate::commands_s07::profiles_of(&client).await?;
    profiles
        .iter()
        .find(|profile| profile.id == entry.profile_id)
        .map(|profile| profile.defaults)
        .ok_or_else(|| "the installed profile no longer exists on its server".to_string())
}

/// The line of an installed profile on the server.
///
/// It says how many documents are waiting for that profile on the server, and it says
/// whether the profile is turned off on the server. A profile that is turned off cannot be
/// used to print, and the person sees that here.
async fn installed_queue(
    State(state): State<Arc<ControlState>>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    let config = state.read_config();
    let list: Installed = installed::load(&state.installed_path).unwrap_or_default();
    let Some(entry) = list.of_profile(&profile_id).cloned() else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no printer of the profile '{profile_id}' on this machine"),
        );
    };

    // The server of the printer is looked for. A printer that was made before the field
    // with the name of the server was there uses the first server of the client.
    let server_name = if entry.server.is_empty() {
        config.servers.first().map(|s| s.name.clone()).unwrap_or_default()
    } else {
        entry.server.clone()
    };
    let Some(server_entry) = config.server(&server_name).cloned() else {
        return fail(
            StatusCode::NOT_FOUND,
            "there is no server for that printer on this machine",
        );
    };
    let (host, port) = crate::commands_s07::split_address(&server_entry.address);
    let client = crate::api_client::ApiClient::new(host, port, server_entry.fingerprint.clone())
        .with_token(server_entry.token.clone());

    match crate::commands_s07::queue_of(&client, &profile_id).await {
        Ok(queue) => Json(serde_json::json!({
            "profile_id": queue.profile_id,
            "profile_name": queue.profile_name,
            "enabled": queue.enabled,
            "waiting": queue.waiting,
            "server": server_name,
            "printer_name": entry.printer_name,
        }))
        .into_response(),
        Err(error) => fail(StatusCode::BAD_GATEWAY, error),
    }
}

/// Open the settings of the printer of a profile.
///
/// It opens the window of the properties of the printer of Windows, so the settings of the
/// paper, the colour, the both sides and the copies are the ones of Windows, and they show
/// up in the print window of every program.
async fn open_properties(
    State(state): State<Arc<ControlState>>,
    AxumPath(profile_id): AxumPath<String>,
) -> Response {
    let list = installed::load(&state.installed_path).unwrap_or_default();
    let Some(entry) = list.of_profile(&profile_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            format!("there is no printer of the profile '{profile_id}' on this machine"),
        );
    };

    match installer::open_properties(&entry.printer_name) {
        Ok(()) => Json(serde_json::json!({ "opened": entry.printer_name })).into_response(),
        Err(error) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the settings of the printer cannot be opened: {error}"),
        ),
    }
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
        [(
            axum::http::header::CONTENT_TYPE,
            "text/css; charset=utf-8",
        )],
        STYLE_CSS,
    )
        .into_response()
}

/// The manifest of the page.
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
const INDEX_HTML: &str = include_str!("../client-ui/index.html");
const APP_JS: &str = include_str!("../client-ui/app.js");
const STYLE_CSS: &str = include_str!("../client-ui/style.css");
const MANIFEST: &str = include_str!("../client-ui/manifest.webmanifest");
const SERVICE_WORKER: &str = include_str!("../client-ui/sw.js");

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http_body_util::BodyExt;
    use rusty_proto::options::{PrintPages, PrintSides};
    use tower::ServiceExt;

    #[tokio::test]
    async fn print_options_are_saved_and_returned_for_an_installed_profile() {
        let dir = tempfile::tempdir().expect("temporary folder");
        let installed_path = dir.path().join("client.json");
        let mut list = Installed::default();
        list.put(installed::InstalledEntry::new(
            "profile-1",
            "Kasir",
            "Rusty Kasir",
            dir.path().join("out.pdf").to_string_lossy(),
        ));
        installed::save(&installed_path, &list).expect("installed entry is saved");

        let state = Arc::new(ControlState::new(
            dir.path().join("client.toml"),
            dir.path().join("spool"),
            installed_path.clone(),
        ));
        let app = router(state);
        let options = PrintOptions {
            copies: 4,
            pages: PrintPages::Odd,
            sides: PrintSides::DuplexLong,
            ..PrintOptions::default()
        };
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("PUT")
                    .uri("/control/api/installed/profile-1/options")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&options).expect("options serialize"),
                    ))
                    .expect("request builds"),
            )
            .await
            .expect("request completes");
        assert_eq!(response.status(), StatusCode::OK);

        let saved = installed::load(&installed_path).expect("installed list reads");
        assert_eq!(
            saved
                .of_profile("profile-1")
                .and_then(|entry| entry.options),
            Some(options)
        );

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/control/api/installed/profile-1/options")
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("request completes");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("response body reads")
            .to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).expect("response is JSON");
        let returned: PrintOptions =
            serde_json::from_value(body["options"].clone()).expect("print options are returned");
        assert_eq!(returned, options);
    }

    #[tokio::test]
    async fn invalid_print_options_are_rejected_without_saving() {
        let dir = tempfile::tempdir().expect("temporary folder");
        let installed_path = dir.path().join("client.json");
        let mut list = Installed::default();
        list.put(installed::InstalledEntry::new(
            "profile-1",
            "Kasir",
            "Rusty Kasir",
            dir.path().join("out.pdf").to_string_lossy(),
        ));
        installed::save(&installed_path, &list).expect("installed entry is saved");

        let state = Arc::new(ControlState::new(
            dir.path().join("client.toml"),
            dir.path().join("spool"),
            installed_path.clone(),
        ));
        let options = PrintOptions {
            copies: 0,
            ..PrintOptions::default()
        };
        let app = router(state);
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("PUT")
                    .uri("/control/api/installed/profile-1/options")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&options).expect("options serialize"),
                    ))
                    .expect("request builds"),
            )
            .await
            .expect("request completes");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let saved = installed::load(&installed_path).expect("installed list reads");
        assert_eq!(
            saved
                .of_profile("profile-1")
                .and_then(|entry| entry.options),
            None
        );

        let mut unknown_option =
            serde_json::to_value(PrintOptions::default()).expect("options serialize");
        unknown_option["quality"] = serde_json::json!("high");
        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .method("PUT")
                    .uri("/control/api/installed/profile-1/options")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&unknown_option).expect("options serialize"),
                    ))
                    .expect("request builds"),
            )
            .await
            .expect("request completes");
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
