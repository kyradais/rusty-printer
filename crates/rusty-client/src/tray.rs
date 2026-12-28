//! The tray of the client: the icon in the corner of the screen and its menu.
//!
//! The menu of the tray of the client has:
//!
//! - the list of the profiles that are installed on this machine, and not the ones of the
//!   server, because the client is the one that has the printers,
//! - the number of the documents that are waiting on the server for each of them,
//! - a click on one of them opens the properties of the printer of it,
//! - a button to open the dashboard again,
//! - a button to go out of the client for good.
//!
//! The tray is only on Windows. On the other machines there is no tray, and the dashboard is
//! the only door to the client.

use std::sync::Arc;
use std::time::Duration;

use rusty_tray::{Tray, TrayAction, TrayProfile};

use crate::control_api::ControlState;
use crate::installed::{self, Installed};

/// How often the menu of the tray is made again.
const REFRESH: Duration = Duration::from_secs(4);

/// Start the tray of the client.
///
/// It returns the tray, so the thread of the program can read what the person clicks.
pub fn spawn(state: Arc<ControlState>, dashboard: &str) -> Result<Arc<Tray>, String> {
    // The address of the dashboard is kept as a text of its own, because the thread of the
    // tray lives longer than this function.
    let dashboard = dashboard.to_string();
    let tray = Arc::new(Tray::new("Rusty Printer Client", &dashboard)?);
    let Some(actions) = tray.take_actions() else {
        return Err("the tray cannot give its events".to_string());
    };

    let state_for_clicks = Arc::clone(&state);
    let dashboard_for_thread = dashboard.clone();

    // The thread that watches the clicks of the person.
    std::thread::spawn(move || {
        while let Ok(action) = actions.recv() {
            match action {
                TrayAction::OpenDashboard => {
                    open_in_browser(&dashboard_for_thread);
                }
                TrayAction::Exit => {
                    println!("rusty-client: the tray says to go out. The client goes out.");
                    std::process::exit(0);
                }
                TrayAction::ToggleProfile { id, .. } => {
                    // In the client, a click on a profile opens the properties of its
                    // printer. There is no on and off in the client, because the on and off
                    // of a profile belongs to the server.
                    //
                    // The name of the printer is looked for in the list of the printers
                    // that are installed, because the tray only knows the identity of the
                    // profile.
                    let name = printer_name_of(&state_for_clicks, &id);
                    println!("rusty-client: the properties of '{name}' are opened.");
                    if let Err(error) = open_properties_of(&state_for_clicks, &id) {
                        eprintln!("rusty-client: the properties of '{name}' cannot be opened: {error}");
                    }
                }
            }
        }
    });

    // The thread that makes the menu again and again.
    let tray_for_loop = Arc::clone(&tray);
    let state_for_menu = Arc::clone(&state);
    std::thread::spawn(move || loop {
        let profiles = profiles_for_tray(&state_for_menu);
        tray_for_loop.set_profiles(profiles);
        std::thread::sleep(REFRESH);
    });

    // The thread that watches the line of the profiles on the servers.
    //
    // The line is asked for over the network, and the network is slow sometimes, so it is
    // asked for here, in the background, and the answer is put in the cache of the state.
    // The tray reads the cache and never waits for the network.
    let state_for_queue = Arc::clone(&state);
    // The work of the line needs the runtime of the program, so it is put in the runtime and
    // not in a thread of its own.
    tokio::runtime::Handle::current().spawn(async move {
        loop {
            refresh_queues(&state_for_queue).await;
            tokio::time::sleep(REFRESH).await;
        }
    });

    Ok(tray)
}

/// Ask the servers for the line of the profiles that are installed, and put the answers in
/// the cache of the state.
async fn refresh_queues(state: &Arc<ControlState>) {
    let config = state.read_config();
    let list = installed::load(&state.installed_path).unwrap_or_default();
    let mut out: Vec<crate::control_api::QueueInfo> = Vec::new();

    for entry in &list.printers {
        // The server of the printer is looked for. A printer that was made before the
        // field with the name of the server was there uses the first server of the client.
        let server_name = if entry.server.is_empty() {
            config
                .servers
                .first()
                .map(|server| server.name.clone())
                .unwrap_or_default()
        } else {
            entry.server.clone()
        };
        let Some(server) = config.server(&server_name) else {
            continue;
        };
        let (host, port) = crate::commands_s07::split_address(&server.address);
        let client = crate::api_client::ApiClient::new(host, port, server.fingerprint.clone())
            .with_token(server.token.clone());

        match crate::commands_s07::queue_of(&client, &entry.profile_id).await {
            Ok(queue) => out.push(crate::control_api::QueueInfo {
                profile_id: queue.profile_id,
                profile_name: queue.profile_name,
                printer_name: entry.printer_name.clone(),
                enabled: queue.enabled,
                waiting: queue.waiting,
            }),
            // A server that is not there is not a reason to say anything. The line of the
            // profile is simply not known, and the tray shows it as it was the last time.
            Err(_) => continue,
        }
    }

    if let Ok(mut queues) = state.queues.lock() {
        *queues = out;
    }
}

/// The profiles that are installed on this machine, in the shape the tray wants them.
///
/// Only the profiles that are installed are here, and not the ones of the server: the client
/// is the one that has the printers, and the tray shows the line of those.
///
/// The line comes out of the cache of the state. The cache is filled in the background by
/// the thread that watches the servers, so the tray never waits for the network.
fn profiles_for_tray(state: &Arc<ControlState>) -> Vec<TrayProfile> {
    let installed = installed::load(&state.installed_path).unwrap_or_default();
    let queues = state
        .queues
        .lock()
        .map(|queues| queues.clone())
        .unwrap_or_default();

    installed
        .printers
        .iter()
        .map(|printer| {
            let queue = queues
                .iter()
                .find(|queue| queue.profile_id == printer.profile_id);
            TrayProfile {
                id: printer.profile_id.clone(),
                name: printer.profile_name.clone(),
                enabled: queue.map(|queue| queue.enabled).unwrap_or(true),
                waiting: queue.map(|queue| queue.waiting).unwrap_or(0),
            }
        })
        .collect()
}

/// The name of the printer of a profile that is installed.
fn printer_name_of(state: &Arc<ControlState>, profile_id: &str) -> String {
    let installed = installed::load(&state.installed_path).unwrap_or_default();
    installed
        .printers
        .iter()
        .find(|printer| printer.profile_id == profile_id)
        .map(|printer| printer.printer_name.clone())
        .unwrap_or_else(|| profile_id.to_string())
}

/// Open the properties of the printer of a profile.
fn open_properties_of(state: &Arc<ControlState>, profile_id: &str) -> Result<(), String> {
    let installed: Installed = installed::load(&state.installed_path).unwrap_or_default();
    let printer = installed
        .printers
        .iter()
        .find(|printer| printer.profile_id == profile_id)
        .ok_or_else(|| format!("the profile '{profile_id}' is not installed on this machine"))?;
    crate::installer::open_properties(&printer.printer_name).map_err(|e| e.to_string())
}

/// Open the dashboard in the browser of the person.
///
/// It is done with the program of Windows, so the browser of the person is used, and not a
/// browser that is inside this program.
pub fn open_in_browser(url: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}
