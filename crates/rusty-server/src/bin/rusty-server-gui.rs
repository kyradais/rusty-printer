#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use rusty_server::config::{self, Config};

fn main() -> ExitCode {
    match launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            show_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn launch() -> Result<(), String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("the GUI launcher's path cannot be read: {error}"))?;
    let server = sibling_executable(&executable, "rusty-server");
    if !server.is_file() {
        return Err(format!(
            "the server program is missing next to the GUI launcher: {}",
            server.display()
        ));
    }

    let log_path = log_path()?;
    let log = open_log(&log_path)?;
    let error_log = log
        .try_clone()
        .map_err(|error| format!("the server log cannot be opened: {error}"))?;
    append_log(&log_path, "the server GUI launcher is starting the server")?;

    let mut command = Command::new(server);
    command
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(error_log));

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }

    command.spawn().map_err(|error| {
        let message = format!("the server could not be started: {error}");
        let _ = append_log(&log_path, &message);
        message
    })?;
    Ok(())
}

fn log_path() -> Result<PathBuf, String> {
    let mut config = Config::default();
    config::load(&mut config)?;
    Ok(rusty_proto::runlog::path_in(&config.data_dir))
}

fn open_log(path: &Path) -> Result<std::fs::File, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("the server log folder cannot be made: {error}"))?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("the server log cannot be opened: {error}"))
}

fn append_log(path: &Path, text: &str) -> Result<(), String> {
    let mut log = open_log(path)?;
    writeln!(log, "{text}").map_err(|error| format!("the server log cannot be written: {error}"))
}

fn sibling_executable(current: &Path, name: &str) -> PathBuf {
    let mut filename = OsString::from(name);
    if cfg!(windows) {
        filename.push(".exe");
    }
    current.with_file_name(filename)
}

fn show_error(message: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = "Rusty Printer Server"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    eprintln!("rusty-server-gui: {message}");
}
