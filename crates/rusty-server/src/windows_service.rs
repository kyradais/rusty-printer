//! Windows Service Control Manager operations for the server.

use std::sync::atomic::{AtomicBool, Ordering};

pub const SERVICE_NAME: &str = "RustyPrinterServer";

static STOP: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static SERVICE_HANDLER_READY: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
static SERVICE_CURRENT_STATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static SERVICE_CHECKPOINT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static SERVICE_HANDLE: std::sync::atomic::AtomicPtr<std::ffi::c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    NotInstalled,
    Stopped,
    Pending,
    Running,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotInstalled => "not installed",
            Self::Stopped => "stopped",
            Self::Pending => "starting or stopping",
            Self::Running => "running",
        }
    }
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

pub fn must_stop() -> bool {
    STOP.load(Ordering::SeqCst)
}

pub fn request_stop() -> bool {
    #[cfg(windows)]
    {
        if SERVICE_HANDLE.load(Ordering::SeqCst).is_null() {
            return false;
        }
        STOP.store(true, Ordering::SeqCst);
        true
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn report_status(state: u32, wait_hint: u32) -> u32 {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_SERVICE_NOT_ACTIVE};
    use windows_sys::Win32::System::Services::{
        SetServiceStatus, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_START_PENDING,
        SERVICE_STATUS, SERVICE_STOP_PENDING, SERVICE_WIN32_OWN_PROCESS,
    };

    let handle = SERVICE_HANDLE.load(Ordering::SeqCst);
    if handle.is_null() {
        return ERROR_SERVICE_NOT_ACTIVE;
    }
    let checkpoint = if state == SERVICE_START_PENDING || state == SERVICE_STOP_PENDING {
        SERVICE_CHECKPOINT.fetch_add(1, Ordering::SeqCst) + 1
    } else {
        SERVICE_CHECKPOINT.store(0, Ordering::SeqCst);
        0
    };
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING {
            SERVICE_CONTROL_STOP
        } else {
            0
        },
        dwWin32ExitCode: 0,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: checkpoint,
        dwWaitHint: wait_hint,
    };
    if unsafe { SetServiceStatus(handle, &status) } == 0 {
        return unsafe { GetLastError() };
    }
    SERVICE_CURRENT_STATE.store(state, Ordering::SeqCst);
    0
}

#[cfg(windows)]
pub fn run_as_service() -> Result<bool, String> {
    use std::sync::mpsc;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, StartServiceCtrlDispatcherW, SERVICE_CONTROL_INTERROGATE,
        SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STOP_PENDING,
        SERVICE_TABLE_ENTRYW,
    };

    static SERVICE_NAME_WIDE: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());

    STOP.store(false, Ordering::SeqCst);
    SERVICE_HANDLER_READY.store(false, Ordering::SeqCst);
    SERVICE_CURRENT_STATE.store(0, Ordering::SeqCst);
    SERVICE_CHECKPOINT.store(0, Ordering::SeqCst);
    if let Ok(mut name) = SERVICE_NAME_WIDE.lock() {
        *name = wide(SERVICE_NAME);
    }
    let name_ptr = {
        let name = SERVICE_NAME_WIDE
            .lock()
            .map_err(|_| "the service name lock is poisoned".to_string())?;
        name.as_ptr() as *mut u16
    };

    unsafe extern "system" fn handler(
        control: u32,
        _event: u32,
        _data: *mut std::ffi::c_void,
        _context: *mut std::ffi::c_void,
    ) -> u32 {
        match control {
            SERVICE_CONTROL_STOP => {
                STOP.store(true, Ordering::SeqCst);
                report_status(SERVICE_STOP_PENDING, 30000)
            }
            SERVICE_CONTROL_INTERROGATE => {
                let state = SERVICE_CURRENT_STATE.load(Ordering::SeqCst);
                let wait_hint = if state == SERVICE_RUNNING { 0 } else { 30000 };
                report_status(state, wait_hint)
            }
            _ => 0,
        }
    }

    unsafe extern "system" fn service_main(_args: u32, _argv: *mut windows_sys::core::PWSTR) {
        let name_ptr = {
            let name = SERVICE_NAME_WIDE.lock();
            match name {
                Ok(name) => name.as_ptr(),
                Err(_) => std::ptr::null(),
            }
        };
        let handle = RegisterServiceCtrlHandlerExW(name_ptr, Some(handler), std::ptr::null());
        if handle.is_null() {
            return;
        }
        SERVICE_HANDLE.store(handle, Ordering::SeqCst);
        if report_status(SERVICE_START_PENDING, 30000) != 0 {
            return;
        }
        SERVICE_HANDLER_READY.store(true, Ordering::SeqCst);
        let mut last_checkpoint = std::time::Instant::now();
        while !STOP.load(Ordering::SeqCst) {
            if SERVICE_CURRENT_STATE.load(Ordering::SeqCst) == SERVICE_START_PENDING
                && last_checkpoint.elapsed() >= std::time::Duration::from_secs(10)
            {
                if report_status(SERVICE_START_PENDING, 30000) != 0 {
                    STOP.store(true, Ordering::SeqCst);
                    break;
                }
                last_checkpoint = std::time::Instant::now();
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name_ptr,
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: std::ptr::null_mut(),
            lpServiceProc: None,
        },
    ];
    let table = Box::leak(Box::new(table));
    let table_address = table.as_ptr() as usize;
    let (sender, receiver) = mpsc::channel();

    std::thread::spawn(move || {
        let table = table_address as *const SERVICE_TABLE_ENTRYW;
        let ok = unsafe { StartServiceCtrlDispatcherW(table) };
        if ok == 0 {
            let _ = sender.send(unsafe { GetLastError() });
        }
    });

    for _ in 0..200 {
        if SERVICE_HANDLER_READY.load(Ordering::SeqCst) {
            return Ok(true);
        }
        match receiver.try_recv() {
            Ok(1063) => return Ok(false),
            Ok(code) => {
                return Err(format!(
                    "the service cannot connect to the Windows service manager: error {code}"
                ));
            }
            Err(mpsc::TryRecvError::Disconnected | mpsc::TryRecvError::Empty) => {}
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Err("the Windows service manager did not start the service in time".to_string())
}

#[cfg(windows)]
pub fn mark_running() -> Result<(), String> {
    use windows_sys::Win32::System::Services::SERVICE_RUNNING;

    let error = report_status(SERVICE_RUNNING, 0);
    if error == 0 {
        Ok(())
    } else {
        Err(format!(
            "the Windows service cannot report that it is running: error {error}"
        ))
    }
}

#[cfg(not(windows))]
pub fn mark_running() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn finish() -> Result<(), String> {
    use windows_sys::Win32::System::Services::SERVICE_STOPPED;

    STOP.store(true, Ordering::SeqCst);
    let handle = SERVICE_HANDLE.load(Ordering::SeqCst);
    if handle.is_null() {
        return Ok(());
    }
    let error = report_status(SERVICE_STOPPED, 0);
    if error == 0 {
        Ok(())
    } else {
        Err(format!(
            "the Windows service cannot report that it stopped: error {error}"
        ))
    }
}

#[cfg(not(windows))]
pub fn run_as_service() -> Result<bool, String> {
    Err("Windows Service mode is only supported on Windows".to_string())
}

#[cfg(not(windows))]
pub fn finish() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn install(executable: &str, data_dir: &std::path::Path) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, CreateServiceW, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, SERVICE_WIN32_OWN_PROCESS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the Windows service manager cannot be opened; administrator rights are required (error {})",
                GetLastError()
            ));
        }
        let name = wide(SERVICE_NAME);
        let existing = OpenServiceW(manager, name.as_ptr(), SERVICE_ALL_ACCESS);
        if !existing.is_null() {
            CloseServiceHandle(existing);
            CloseServiceHandle(manager);
            return Err(format!("the service '{SERVICE_NAME}' is already installed"));
        }
        let command = wide(&service_command_line(executable, data_dir));
        let service = CreateServiceW(
            manager,
            name.as_ptr(),
            name.as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_AUTO_START,
            SERVICE_ERROR_NORMAL,
            command.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        );
        if service.is_null() {
            let code = GetLastError();
            CloseServiceHandle(manager);
            return Err(format!(
                "the service '{SERVICE_NAME}' cannot be installed: error {code}"
            ));
        }
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn install(_executable: &str, _data_dir: &std::path::Path) -> Result<(), String> {
    Err("Windows Service commands are only supported on Windows".to_string())
}

#[cfg(windows)]
pub fn uninstall() -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, DeleteService, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the Windows service manager cannot be opened (error {})",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(SERVICE_NAME).as_ptr(), SERVICE_ALL_ACCESS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Ok(());
        }
        let ok = DeleteService(service);
        let code = GetLastError();
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 {
            return Err(format!(
                "the service '{SERVICE_NAME}' cannot be uninstalled: error {code}"
            ));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn uninstall() -> Result<(), String> {
    Err("Windows Service commands are only supported on Windows".to_string())
}

#[cfg(windows)]
pub fn start() -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, StartServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the Windows service manager cannot be opened (error {})",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(SERVICE_NAME).as_ptr(), SERVICE_ALL_ACCESS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Err(format!("the service '{SERVICE_NAME}' is not installed"));
        }
        let ok = StartServiceW(service, 0, std::ptr::null());
        let code = GetLastError();
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 && code != 1056 {
            return Err(format!(
                "the service '{SERVICE_NAME}' cannot be started: error {code}"
            ));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn start() -> Result<(), String> {
    Err("Windows Service commands are only supported on Windows".to_string())
}

#[cfg(windows)]
pub fn stop() -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS, SERVICE_CONTROL_STOP, SERVICE_STATUS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the Windows service manager cannot be opened (error {})",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(SERVICE_NAME).as_ptr(), SERVICE_ALL_ACCESS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Err(format!("the service '{SERVICE_NAME}' is not installed"));
        }
        let mut status: SERVICE_STATUS = std::mem::zeroed();
        let ok = ControlService(service, SERVICE_CONTROL_STOP, &mut status);
        let code = GetLastError();
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 && code != 1062 {
            return Err(format!(
                "the service '{SERVICE_NAME}' cannot be stopped: error {code}"
            ));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn stop() -> Result<(), String> {
    Err("Windows Service commands are only supported on Windows".to_string())
}

#[cfg(windows)]
pub fn status() -> Result<State, String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
        SERVICE_QUERY_STATUS, SERVICE_STATUS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if manager.is_null() {
            return Err(format!(
                "the Windows service manager cannot be opened (error {})",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(SERVICE_NAME).as_ptr(), SERVICE_QUERY_STATUS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Ok(State::NotInstalled);
        }
        let mut service_status: SERVICE_STATUS = std::mem::zeroed();
        let ok = QueryServiceStatus(service, &mut service_status);
        let code = GetLastError();
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 {
            return Err(format!(
                "the state of the service cannot be read: error {code}"
            ));
        }
        Ok(match service_status.dwCurrentState {
            1 => State::Stopped,
            2 | 3 => State::Pending,
            4 => State::Running,
            _ => State::Stopped,
        })
    }
}

#[cfg(not(windows))]
pub fn status() -> Result<State, String> {
    Err("Windows Service commands are only supported on Windows".to_string())
}

#[cfg(windows)]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

#[cfg(any(windows, test))]
fn service_command_line(executable: &str, data_dir: &std::path::Path) -> String {
    format!(
        "{} service run --data-dir {}",
        quote_windows_arg(executable),
        quote_windows_arg(&data_dir.display().to_string())
    )
}

#[cfg(any(windows, test))]
fn quote_windows_arg(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    let mut backslashes = 0;
    for character in value.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(character);
                backslashes = 0;
            }
        }
    }
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::{quote_windows_arg, service_command_line};
    use std::path::Path;

    #[test]
    fn service_command_line_keeps_paths_with_spaces_as_single_arguments() {
        assert_eq!(
            service_command_line(
                r"C:\Program Files\Rusty Printer\rusty-server.exe",
                Path::new(r"C:\ProgramData\Rusty Printer\Server")
            ),
            r#""C:\Program Files\Rusty Printer\rusty-server.exe" service run --data-dir "C:\ProgramData\Rusty Printer\Server""#
        );
    }

    #[test]
    fn windows_argument_quoting_preserves_trailing_backslashes() {
        assert_eq!(
            quote_windows_arg(r"C:\Rusty Printer\data\\"),
            "\"C:\\Rusty Printer\\data\\\\\\\\\""
        );
    }
}
