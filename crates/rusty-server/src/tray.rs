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

#[cfg(windows)]
use crate::admin_api::ADMIN_PORT;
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

/// Start the tray in a separate user-session process and connect it to the service admin API.
#[cfg(windows)]
pub fn spawn_separate(dashboard: &str) -> Result<Arc<Tray>, String> {
    let dashboard = dashboard.to_string();
    let tray = Arc::new(Tray::new("Rusty Printer Server", &dashboard)?);
    let Some(actions) = tray.take_actions() else {
        return Err("the tray cannot give its events".to_string());
    };

    let dashboard_for_actions = dashboard.clone();
    std::thread::spawn(move || {
        while let Ok(action) = actions.recv() {
            match action {
                TrayAction::OpenDashboard => open_in_browser(&dashboard_for_actions),
                TrayAction::Exit => match admin_api_request("POST", "/admin/api/server/stop", None)
                {
                    Ok(_) => std::process::exit(0),
                    Err(error) => {
                        eprintln!("rusty-server: the service cannot be stopped: {error}");
                    }
                },
                TrayAction::ToggleProfile { id, .. } => {
                    if let Err(error) = toggle_remote_profile(&id) {
                        eprintln!("rusty-server: the profile cannot be changed: {error}");
                    }
                }
            }
        }
    });

    let tray_for_loop = Arc::clone(&tray);
    std::thread::spawn(move || loop {
        match profiles_for_service() {
            Ok(profiles) => tray_for_loop.set_profiles(profiles),
            Err(error) => {
                eprintln!("rusty-server: the service profiles cannot be read: {error}");
                tray_for_loop.set_profiles(Vec::new());
            }
        }
        std::thread::sleep(REFRESH);
    });

    Ok(tray)
}

#[cfg(not(windows))]
pub fn spawn_separate(_dashboard: &str) -> Result<Arc<Tray>, String> {
    Err("the server tray is only supported on Windows".to_string())
}

#[cfg(windows)]
#[derive(serde::Deserialize)]
struct ServiceProfile {
    id: String,
    name: String,
    enabled: bool,
    waiting: usize,
}

#[cfg(windows)]
#[derive(serde::Deserialize)]
struct ServiceProfilesResponse {
    profiles: Vec<ServiceProfile>,
}

#[cfg(windows)]
fn profiles_for_service() -> Result<Vec<TrayProfile>, String> {
    let body = admin_api_request("GET", "/admin/api/profiles", None)?;
    let response: ServiceProfilesResponse = serde_json::from_slice(&body)
        .map_err(|error| format!("invalid profiles response: {error}"))?;
    Ok(response
        .profiles
        .into_iter()
        .map(|profile| TrayProfile {
            id: profile.id,
            name: profile.name,
            enabled: profile.enabled,
            waiting: profile.waiting,
        })
        .collect())
}

#[cfg(windows)]
fn toggle_remote_profile(id: &str) -> Result<(), String> {
    let profiles = profiles_for_service()?;
    let profile = profiles
        .iter()
        .find(|profile| profile.id == id)
        .ok_or_else(|| format!("the profile '{id}' is no longer available"))?;
    let path = format!("/admin/api/profiles/{}", path_segment(id));
    let body = serde_json::to_vec(&serde_json::json!({ "enabled": !profile.enabled }))
        .map_err(|error| format!("the profile change cannot be encoded: {error}"))?;
    admin_api_request("PATCH", &path, Some(&body)).map(|_| ())
}

#[cfg(windows)]
fn path_segment(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(windows)]
fn admin_api_request(method: &str, path: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};

    const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
    let address = SocketAddr::from(([127, 0, 0, 1], ADMIN_PORT));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| format!("the localhost admin API cannot be reached: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("the localhost admin API timeout cannot be set: {error}"))?;
    let body_len = body.map_or(0, <[u8]>::len);
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{ADMIN_PORT}\r\nConnection: close\r\n"
    );
    if body.is_some() {
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {body_len}\r\n"
        ));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .and_then(|()| {
            if let Some(body) = body {
                stream.write_all(body)
            } else {
                Ok(())
            }
        })
        .map_err(|error| format!("the localhost admin API request failed: {error}"))?;

    let mut response = Vec::new();
    stream
        .take((MAX_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut response)
        .map_err(|error| format!("the localhost admin API response failed: {error}"))?;
    if response.len() > MAX_RESPONSE_BYTES {
        return Err("the localhost admin API response is too large".to_string());
    }
    let header_end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| "the localhost admin API response has no header terminator".to_string())?;
    let headers = std::str::from_utf8(&response[..header_end])
        .map_err(|error| format!("the localhost admin API headers are invalid: {error}"))?;
    let status = headers
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| "the localhost admin API response has an invalid status line".to_string())?;
    let encoded_body = &response[header_end + 4..];
    let body = if headers.lines().any(|line| {
        line.split_once(':').is_some_and(|(name, value)| {
            name.eq_ignore_ascii_case("transfer-encoding")
                && value.trim().eq_ignore_ascii_case("chunked")
        })
    }) {
        decode_chunked(encoded_body, MAX_RESPONSE_BYTES)?
    } else {
        let mut expected_len = None;
        for line in headers.lines().skip(1) {
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    let parsed = value.trim().parse::<usize>().map_err(|error| {
                        format!("the localhost admin API content length is invalid: {error}")
                    })?;
                    if expected_len.is_some_and(|existing| existing != parsed) {
                        return Err(
                            "the localhost admin API has conflicting content lengths".into()
                        );
                    }
                    expected_len = Some(parsed);
                }
            }
        }
        let expected_len = expected_len
            .ok_or_else(|| "the localhost admin API response has no content length".to_string())?;
        if expected_len != encoded_body.len() {
            return Err("the localhost admin API response length does not match its header".into());
        }
        encoded_body.to_vec()
    };
    if !(200..300).contains(&status) {
        return Err(format!(
            "the localhost admin API returned HTTP {status}: {}",
            String::from_utf8_lossy(&body)
        ));
    }
    Ok(body)
}

#[cfg(any(windows, test))]
fn decode_chunked(mut input: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut decoded = Vec::new();
    loop {
        let line_end = input
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or_else(|| "the localhost admin API has an invalid chunk header".to_string())?;
        let size_text = std::str::from_utf8(&input[..line_end])
            .map_err(|error| format!("the localhost admin API chunk size is invalid: {error}"))?
            .split(';')
            .next()
            .ok_or_else(|| "the localhost admin API chunk size is missing".to_string())?;
        let size = usize::from_str_radix(size_text.trim(), 16)
            .map_err(|error| format!("the localhost admin API chunk size is invalid: {error}"))?;
        input = &input[line_end + 2..];
        if size == 0 {
            if input != b"\r\n" {
                return Err("the localhost admin API final chunk is malformed".to_string());
            }
            return Ok(decoded);
        }
        let chunk_len = size
            .checked_add(2)
            .ok_or_else(|| "the localhost admin API chunk size overflows".to_string())?;
        if decoded.len().saturating_add(size) > limit || input.len() < chunk_len {
            return Err("the localhost admin API chunk is too large or incomplete".to_string());
        }
        decoded.extend_from_slice(&input[..size]);
        if &input[size..size + 2] != b"\r\n" {
            return Err("the localhost admin API chunk terminator is invalid".to_string());
        }
        input = &input[size + 2..];
    }
}

/// The profiles of the server, in the shape the tray wants them.
fn profiles_for_tray(state: &Arc<ServerState>) -> Vec<TrayProfile> {
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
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
    let db = state
        .db
        .lock()
        .expect("the lock of the database is not poisoned");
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

#[cfg(test)]
mod tests {
    use super::decode_chunked;

    #[test]
    fn chunked_admin_api_response_is_decoded() {
        let response = decode_chunked(b"4\r\nrust\r\n0\r\n\r\n", 16).expect("valid chunks");
        assert_eq!(response, b"rust");
    }

    #[test]
    fn malformed_or_oversized_admin_api_chunks_are_rejected() {
        assert!(decode_chunked(b"z\r\nrust\r\n0\r\n\r\n", 16).is_err());
        assert!(decode_chunked(b"4\r\nrust\r\n0\r\n\r\n", 3).is_err());
        assert!(decode_chunked(b"4\r\nrust\r\n0\r\n", 16).is_err());
    }
}
