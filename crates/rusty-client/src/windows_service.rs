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
            return Err(format!("the service '{name}' is not installed"));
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

/// The state of the service.
#[cfg(windows)]
pub fn status(name: &str) -> Result<State, String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx,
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
        let mut needed = 0u32;
        // The level 1 is the plain state of the service, without the details of the process.
        let ok = QueryServiceStatusEx(
            service,
            1,
            &mut status as *mut SERVICE_STATUS as *mut u8,
            std::mem::size_of::<SERVICE_STATUS>() as u32,
            &mut needed,
        );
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

/// The state of the service, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn status(_name: &str) -> Result<State, String> {
    Ok(State::NotInstalled)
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
    }
}
