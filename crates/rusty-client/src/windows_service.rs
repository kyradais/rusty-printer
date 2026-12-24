//! The Windows service of the client.
//!
//! The service has to run as the local system and it has to start by itself when the machine
//! starts. That is the job of the Service Control Manager of Windows, and it is done here
//! with the API of Windows directly.
//!
//! **The service runs the same program in the mode `service run`.** So the service is the
//! client itself, and not a second program that has to be kept in step with it.
//!
//! The API of the Service Control Manager is used and not the PowerShell cmdlets, because the
//! cmdlets for services are not on every machine, and `sc.exe` is a command line that is easy
//! to break with a space in a path.
//!
//! On the platforms that are not Windows there is no service, and the functions here say so.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::{Mutex, OnceLock};

/// The file where the service writes what it does.
///
/// The service runs as the local system and its output on the screen goes to the log of the
/// Service Control Manager of Windows, where a person cannot read it. So the service writes
/// its own lines in a file of its own.
#[cfg(windows)]
static LOG: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();

/// The path of the log of the service.
#[cfg(windows)]
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Say where the service writes its log.
#[cfg(windows)]
pub fn set_log_path(path: PathBuf) {
    let _ = LOG_PATH.set(path.clone());
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    let _ = LOG.set(Mutex::new(file));
}

/// Write one line in the log of the service, on a machine that is not Windows.
///
/// There is no service here, so there is no log of a service.
#[cfg(not(windows))]
pub fn log_panic(text: &str) {
    eprintln!("{text}");
}

/// Write a fault that made the program fall apart in the log of the service.
#[cfg(windows)]
pub fn log_panic(text: &str) {
    log_line(text);
}

/// Write one line in the log of the service.
///
/// A line that cannot be written is not a fault: the log is there to help a person, and the
/// service must keep running even when the log is not there.
#[cfg(windows)]
fn log_line(text: &str) {
    use std::io::Write;
    if let Some(lock) = LOG.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{text}");
                let _ = file.flush();
            }
        }
    }
    if let Some(path) = LOG_PATH.get() {
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map(|mut file| {
                use std::io::Write;
                let _ = writeln!(file, "{text}");
                let _ = file.flush();
            });
    }
}

/// Say where the service writes its log, on a machine that is not Windows.
///
/// There is no service here, so there is no log of a service.
#[cfg(not(windows))]
pub fn set_log_path(_path: PathBuf) {}

/// The state of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The service is not installed.
    NotInstalled,
    /// The service is stopped.
    Stopped,
    /// The service is starting or stopping.
    Pending,
    /// The service is running.
    Running,
}

impl State {
    /// The name of the state, for the user.
    pub fn as_str(self) -> &'static str {
        match self {
            State::NotInstalled => "not installed",
            State::Stopped => "stopped",
            State::Pending => "starting or stopping",
            State::Running => "running",
        }
    }
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The flag that says the service has to stop.
///
/// The handler of the Service Control Manager runs in its own thread, so the flag has to be
/// something both threads can see.
static STOP: AtomicBool = AtomicBool::new(false);

/// Ask the loop of the service to stop.
pub fn ask_to_stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Whether the loop of the service has to stop.
pub fn must_stop() -> bool {
    STOP.load(Ordering::SeqCst)
}

/// Install the service, so it starts by itself when the machine starts.
///
/// The service runs the program at `exe` in the mode `service run`.
#[cfg(windows)]
pub fn install(name: &str, exe: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, CreateServiceW, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, SERVICE_WIN32_OWN_PROCESS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the service manager cannot be opened, so the rights of an administrator are needed: the error is {}",
                GetLastError()
            ));
        }

        // The service may already be there. Then nothing is made, and the user is told so,
        // because a second service with the same name would be refused by Windows anyway.
        let existing = OpenServiceW(manager, wide(name).as_ptr(), SERVICE_ALL_ACCESS);
        if !existing.is_null() {
            CloseServiceHandle(existing);
            CloseServiceHandle(manager);
            return Err(format!(
                "the service '{name}' is already installed. Take it away first, with 'service uninstall'."
            ));
        }

        // The path of the program is put between quotes, because a path with a space in it is
        // the normal case in `C:\Program Files`.
        let binary = wide(&format!("\"{exe}\" service run"));
        let service = CreateServiceW(
            manager,
            wide(name).as_ptr(),
            wide(name).as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_AUTO_START,
            SERVICE_ERROR_NORMAL,
            binary.as_ptr(),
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
                "the service '{name}' cannot be made: the error is {code}"
            ));
        }
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
    }
    Ok(())
}

/// Take the service away.
#[cfg(windows)]
pub fn uninstall(name: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, DeleteService, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the service manager cannot be opened, so the rights of an administrator are needed: the error is {}",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(name).as_ptr(), SERVICE_ALL_ACCESS);
        if service.is_null() {
            CloseServiceHandle(manager);
            // The service is not there, so it is already away. That is not a fault.
            return Ok(());
        }
        let ok = DeleteService(service);
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 {
            return Err(format!(
                "the service '{name}' cannot be taken away: the error is {}",
                GetLastError()
            ));
        }
    }
    Ok(())
}

/// Start the service that is installed.
#[cfg(windows)]
pub fn start(name: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, StartServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the service manager cannot be opened: the error is {}",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(name).as_ptr(), SERVICE_ALL_ACCESS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Err(format!("the service '{name}' is not installed"));
        }
        let ok = StartServiceW(service, 0, std::ptr::null());
        // The code of the error is taken before the handles are closed. Closing a handle
        // changes the last error of the system, and then the code of the error would be the
        // code of the closing and not the code of the fault.
        let code = GetLastError();
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 {
            return Err(format!(
                "the service '{name}' cannot be started: the error is {code}"
            ));
        }
    }
    Ok(())
}

/// Stop the service that is running.
#[cfg(windows)]
pub fn stop(name: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, SC_MANAGER_ALL_ACCESS,
        SERVICE_ALL_ACCESS, SERVICE_STATUS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the service manager cannot be opened: the error is {}",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(name).as_ptr(), SERVICE_ALL_ACCESS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Err(format!("the service '{name}' is not installed"));
        }
        // The control 1 is the stop.
        let mut status: SERVICE_STATUS = std::mem::zeroed();
        let ok = ControlService(service, 1, &mut status);
        // The code of the error is taken before the handles are closed, because closing a
        // handle changes the last error of the system.
        let code = GetLastError();
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 {
            // The error 1062 is the one that says the service was not running. Then there is
            // nothing to stop, and that is not a fault.
            if code == 1062 {
                return Ok(());
            }
            return Err(format!(
                "the service '{name}' cannot be stopped: the error is {code}"
            ));
        }
    }
    Ok(())
}

/// The state of the service.
///
/// The plain `QueryServiceStatus` is used and not `QueryServiceStatusEx`, because the second
/// one wants a buffer of `SERVICE_STATUS_PROCESS` for the level of the process, and the plain
/// one wants a `SERVICE_STATUS` and nothing else. With the wrong pair of them, the call
/// fails with the error 124, which is `ERROR_INVALID_LEVEL`.
#[cfg(windows)]
pub fn status(name: &str) -> Result<State, String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
        SC_MANAGER_ALL_ACCESS, SERVICE_QUERY_STATUS, SERVICE_STATUS,
    };

    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS);
        if manager.is_null() {
            return Err(format!(
                "the service manager cannot be opened: the error is {}",
                GetLastError()
            ));
        }
        let service = OpenServiceW(manager, wide(name).as_ptr(), SERVICE_QUERY_STATUS);
        if service.is_null() {
            CloseServiceHandle(manager);
            return Ok(State::NotInstalled);
        }
        let mut status: SERVICE_STATUS = std::mem::zeroed();
        let ok = QueryServiceStatus(service, &mut status);
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        if ok == 0 {
            return Err(format!(
                "the state of the service cannot be read: the error is {}",
                GetLastError()
            ));
        }
        // 1 is stopped, 2 is starting, 3 is stopping, 4 is running.
        Ok(match status.dwCurrentState {
            1 => State::Stopped,
            2 | 3 => State::Pending,
            4 => State::Running,
            _ => State::Stopped,
        })
    }
}

/// Run the program as a real Windows service.
///
/// The Service Control Manager starts the program with the mode `service run`, and the
/// program has to call `StartServiceCtrlDispatcherW` so the manager knows that the service is
/// alive. The manager also sends a stop when the machine is shut down, and that has to be
/// answered with `SetServiceStatus`.
///
/// The function returns `Ok(true)` when the manager took the program, and the caller has to
/// wait for the service to be stopped. It returns `Ok(false)` when the program was not
/// started by the manager, and then the caller runs the loop itself.
///
/// The order of the calls matters, and it is the order of the book of Microsoft:
///
/// 1. `StartServiceCtrlDispatcherW` connects the program to the manager. It blocks, and the
///    manager calls the function of the service when it wants the service to start.
/// 2. That function registers the handler of the controls of the service. The handler has
///    to be registered here, and not before, because the manager only accepts a handler
///    that is registered by the function of the service. A handler that is registered
///    before the dispatcher makes the manager fail with the error 0xC0000005, and then the
///    person who tried to start the service gets the error 1053.
/// 3. The function says that the service is running, and it answers the stops.
#[cfg(windows)]
pub fn run_as_service(name: &str) -> Result<bool, String> {
    use std::sync::mpsc;
    use std::sync::atomic::AtomicPtr;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
        SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_STOP, SERVICE_RUNNING,
        SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STOPPED,
        SERVICE_TABLE_ENTRYW,
    };

    log_line(&format!("the service '{name}' is starting"));

    // The handle of the status of the service is kept where the handler can find it. It is
    // an atomic pointer, because the handler runs in a thread of the manager and the main
    // function runs in a thread of the program.
    static SERVICE_HANDLE: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
    // The name of the service, in the wide form that the manager of Windows wants. It is
    // kept in a static, because the function of the service needs it, and that function is
    // run by the manager and not by this function.
    static SERVICE_NAME: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());

    // The name is given to the heap for good, because the thread that runs the dispatcher
    // uses it, and that thread lives longer than this function.
    let wide_name: Vec<u16> = wide(name);
    if let Ok(mut guard) = SERVICE_NAME.lock() {
        *guard = wide_name.clone();
    }
    let wide_name: &'static mut [u16] = Box::leak(wide_name.into_boxed_slice());
    let wide_name_ptr = wide_name.as_mut_ptr();

    /// Say what the state of the service is.
    unsafe fn say_state(state: u32, wait_hint: u32) {
        let handle = SERVICE_HANDLE.load(std::sync::atomic::Ordering::SeqCst);
        if handle.is_null() {
            return;
        }
        // A running service takes a stop, and the manager only sends the stop to a service
        // that says it takes one.
        let accepted = if state == SERVICE_RUNNING {
            SERVICE_CONTROL_STOP
        } else {
            0
        };
        let status = SERVICE_STATUS {
            dwServiceType: 16,
            dwCurrentState: state,
            dwControlsAccepted: accepted,
            dwWin32ExitCode: 0,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: wait_hint,
        };
        SetServiceStatus(handle, &status);
    }

    unsafe extern "system" fn handler(
        control: u32,
        _event: u32,
        _data: *mut std::ffi::c_void,
        _context: *mut std::ffi::c_void,
    ) -> u32 {
        match control {
            SERVICE_CONTROL_STOP => {
                // The service is asked to stop. The flag is set, and the state is told to the
                // manager, so it does not have to kill the program.
                log_line("the service is asked to stop");
                STOP.store(true, Ordering::SeqCst);
                unsafe { say_state(SERVICE_STOPPED, 0) };
            }
            SERVICE_CONTROL_INTERROGATE => {
                // The manager asks what the state of the service is. The service is still
                // running, and it says so, or the manager thinks it is hung.
                unsafe { say_state(SERVICE_RUNNING, 0) };
            }
            _ => {}
        }
        0
    }

    unsafe extern "system" fn service_main(_args: u32, _argv: *mut windows_sys::core::PWSTR) {
        // The handler of the controls is registered here, and not before the dispatcher is
        // started. This is the order the book of Microsoft gives, and the manager only
        // accepts a handler that is registered by this function.
        let name_ptr = {
            let guard = SERVICE_NAME.lock();
            match guard {
                Ok(guard) => guard.as_ptr(),
                Err(_) => std::ptr::null(),
            }
        };
        let handle = RegisterServiceCtrlHandlerExW(name_ptr, Some(handler), std::ptr::null());
        if handle.is_null() {
            let code = GetLastError();
            log_line(&format!(
                "the service cannot register its handler: the error is {code}"
            ));
            return;
        }
        SERVICE_HANDLE.store(handle, std::sync::atomic::Ordering::SeqCst);

        // The service is starting.
        //
        // The wait hint says how long the manager of Windows waits before it asks again. A
        // wait hint of zero means that the manager gives up at once, and then it says that
        // the service did not answer in time, and the error is 1053. So the hint is put at
        // thirty seconds, the same as the time the manager itself waits.
        unsafe { say_state(SERVICE_START_PENDING, 30000) };
        log_line("the service says that it is starting");

        // The service is running now.
        unsafe { say_state(SERVICE_RUNNING, 0) };
        log_line("the service is running");

        // The function of the service goes back to the manager here, and it does not wait.
        //
        // The book of Microsoft says that this function has to go back within about thirty
        // seconds. A function that waits here looks like a service that does not answer, and
        // the manager of Windows stops such a service after a while. That is what happened:
        // the service was running, and then it was gone without anybody asking it to stop.
        //
        // The work of the service is done by the caller of this function, in a thread of its
        // own, and that thread watches the flag of the stop.
    }

    // The table of the service: the name and the function that runs it.
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: wide_name_ptr,
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: std::ptr::null_mut(),
            lpServiceProc: None,
        },
    ];

    // The table is given to the heap for good, because the thread that runs the dispatcher
    // uses it, and that thread lives longer than this function.
    let table = Box::leak(Box::new(table));
    // The address of the table is carried as a number, because a table of raw pointers
    // cannot be sent between threads by itself.
    let table_address = table.as_ptr() as usize;

    // The channel tells the caller whether the manager of Windows took the program.
    let (sender, receiver) = mpsc::channel::<u32>();

    // The call blocks until the service is stopped, so it goes into a thread of its own.
    // The thread that runs the loop of the client stays free, and it is the one that
    // watches the flag of the stop.
    std::thread::spawn(move || {
        let table = table_address as *const SERVICE_TABLE_ENTRYW;
        let ok = unsafe { StartServiceCtrlDispatcherW(table) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            log_line(&format!(
                "the service cannot talk to the service manager: the error is {code}"
            ));
            let _ = sender.send(code);
        }
    });

    // A program that was not started by the manager of Windows gets the error 1063 from
    // the dispatcher, and it comes back at once. A program that was started by the manager
    // stays in the dispatcher, and nothing comes back. So the answer is waited for a short
    // while, and when nothing comes the manager took the program.
    match receiver.recv_timeout(std::time::Duration::from_millis(2000)) {
        Ok(code) => {
            if code == 1063 {
                log_line("the program was not started by the service manager");
                Ok(false)
            } else {
                Err(format!(
                    "the service cannot talk to the service manager: the error is {code}"
                ))
            }
        }
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(true),
        Err(mpsc::RecvTimeoutError::Disconnected) => Ok(true),
    }
}

/// Install the service, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn install(_name: &str, _exe: &str) -> Result<(), String> {
    Err("the service can only be installed on Windows".to_string())
}

/// Take the service away, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn uninstall(_name: &str) -> Result<(), String> {
    Err("the service can only be taken away on Windows".to_string())
}

/// Start the service, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn start(_name: &str) -> Result<(), String> {
    Err("the service can only be started on Windows".to_string())
}

/// Stop the service, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn stop(_name: &str) -> Result<(), String> {
    Err("the service can only be stopped on Windows".to_string())
}

/// The state of the service, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn status(_name: &str) -> Result<State, String> {
    Ok(State::NotInstalled)
}

/// Run the program as a service, on a machine that is not Windows.
///
/// There is no service manager here, so the caller runs the loop itself.
#[cfg(not(windows))]
pub fn run_as_service(_name: &str) -> Result<bool, String> {
    Ok(false)
}

/// Turn a string into the wide string that the API of Windows wants.
#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_has_a_name_for_the_user() {
        assert_eq!(State::Running.to_string(), "running");
        assert_eq!(State::Stopped.to_string(), "stopped");
        assert_eq!(State::NotInstalled.to_string(), "not installed");
        assert_eq!(State::Pending.to_string(), "starting or stopping");
    }

    #[test]
    fn the_flag_of_the_stop_can_be_set_and_read() {
        // The flag is a static one, so the test is the one that sets it. It is set back at
        // the end, so the other tests of the program are not disturbed by it.
        assert!(!must_stop());
        ask_to_stop();
        assert!(must_stop());
        STOP.store(false, Ordering::SeqCst);
    }

    #[cfg(windows)]
    #[test]
    fn a_wide_string_ends_with_a_zero() {
        assert_eq!(wide("abc"), vec![97, 98, 99, 0]);
    }

    #[cfg(not(windows))]
    #[test]
    fn there_is_no_service_off_windows() {
        assert_eq!(status("rusty-printer-client").unwrap(), State::NotInstalled);
        assert!(install("rusty-printer-client", "/bin/true").is_err());
        assert!(uninstall("rusty-printer-client").is_err());
        assert!(start("rusty-printer-client").is_err());
        assert!(stop("rusty-printer-client").is_err());
        assert!(!run_as_service("rusty-printer-client").unwrap());
    }
}
