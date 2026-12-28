//! The tray of the server: the icon in the corner of the screen and its menu.
//!
//! The menu of the tray of the server has:
//!
//! - the list of the profiles, and a click on one of them turns it off or on at once,
//! - the number of the documents that are waiting for each of them, because the line is
//!   handled by the server,
//! - a button to open the dashboard again,
//! - a button to go out of the server for good.
//!
//! The tray is only on Windows. On the other machines there is no tray, and the dashboard is
//! the only door to the server.
//!
//! The menu is made out of the database, and it is made again every few seconds, so a
//! profile that is made in the dashboard shows up in the tray, and the number of the
//! documents that wait goes with it.

use std::sync::Arc;
use std::time::Duration;

use rusty_tray::{Tray, TrayAction, TrayProfile};

use crate::api::ServerState;
use crate::db;

/// How often the menu of the tray is made again.
const REFRESH: Duration = Duration::from_secs(3);

/// Start the tray of the server.
///
/// It returns the tray, so the thread of the program can read what the person clicks. The
/// work of the clicks happens in the thread of the program, and not in the thread of the
/// tray, so the icon never freezes.
pub fn spawn(state: Arc<ServerState>, dashboard: &str) -> Result<Arc<Tray>, String> {
    // The address of the dashboard is kept as a text of its own, because the thread of the
    // tray lives longer than this function.
    let dashboard = dashboard.to_string();
    let tray = Arc::new(Tray::new("Rusty Printer Server", &dashboard)?);
    let Some(actions) = tray.take_actions() else {
        return Err("the tray cannot give its events".to_string());
    };

    let state_for_clicks = Arc::clone(&state);
    let state_for_menu = Arc::clone(&state);
    let dashboard_for_thread = dashboard.clone();

    // The thread that watches the clicks of the person.
    std::thread::spawn(move || {
        while let Ok(action) = actions.recv() {
            match action {
                TrayAction::OpenDashboard => {
                    open_in_browser(&dashboard_for_thread);
                }
                TrayAction::Exit => {
                    // The server goes out for good. The way out is the same as the one of
                    // the keys Ctrl+C, so the server closes its files in the right way.
                    println!("rusty-server: the tray says to go out. The server goes out.");
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &std::process::id().to_string(), "/T"])
                        .output();
                    std::process::exit(0);
                }
                TrayAction::ToggleProfile { id, .. } => {
                    toggle(&state_for_clicks, &id);
                }
            }
        }
    });

    // The thread that makes the menu again and again.
    let tray_for_loop = Arc::clone(&tray);
    std::thread::spawn(move || loop {
        let profiles = profiles_for_tray(&state_for_menu);
        tray_for_loop.set_profiles(profiles);
        std::thread::sleep(REFRESH);
    });

    Ok(tray)
}

/// The profiles of the server, in the shape the tray wants them.
fn profiles_for_tray(state: &Arc<ServerState>) -> Vec<TrayProfile> {
    let db = state.db.lock().expect("the lock of the database is not poisoned");
    let profiles = db::list_profiles(&db).unwrap_or_default();
    profiles
        .iter()
        .map(|profile| TrayProfile {
            id: profile.id.clone(),
            name: profile.name.clone(),
            enabled: profile.enabled,
            waiting: db::list_queued_jobs(&db, &profile.id)
                .map(|jobs| jobs.len())
                .unwrap_or(0),
        })
        .collect()
}

/// Turn a profile off, or on.
///
/// The name of the profile is looked for in the database, because the tray only knows the
/// identity of it.
fn toggle(state: &Arc<ServerState>, id: &str) {
    let db = state.db.lock().expect("the lock of the database is not poisoned");
    let Some(mut profile) = db::get_profile(&db, id).ok().flatten() else {
        eprintln!("rusty-server: the profile '{id}' is not there any more");
        return;
    };
    let name = profile.name.clone();
    profile.enabled = !profile.enabled;
    match db::update_profile(&db, &profile) {
        Ok(()) => {
            println!(
                "rusty-server: the profile '{name}' is {}",
                if profile.enabled { "on" } else { "off" }
            );
        }
        Err(error) => {
            eprintln!("rusty-server: the profile '{name}' cannot be changed: {error}");
        }
    }
}

/// Open the dashboard in the browser of the person.
///
/// It is done with the program of Windows, so the browser of the person is used, and not
/// a browser that is inside this program.
pub fn open_in_browser(url: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}
