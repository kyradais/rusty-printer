//! The configuration of the client.
//!
//! The client knows about more than one server, so the configuration is a list of servers.
//! Each one has the address, the name, the fingerprint of the certificate of the server and
//! the token of the client on it.
//!
//! The file is TOML and it lives in the data folder of the client:
//!
//! ```text
//! %ProgramData%\rusty-printer\client\client.toml
//!
//! When the folder of the program data cannot be written in, which is the case for a person
//! who is not an administrator, the folder of the user is used instead.
//! ```
//!
//! The token is in there, so the folder has to be for the service account only. On Linux and
//! on macOS the folder is `~/.config/rusty-printer/client.toml`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The name of the folder of the program in the folder of the program data.
///
/// It is the same name as the one of the server, in the same small letters. Windows does not
/// tell the small letters from the big ones, so the two programs share one folder and not
/// two.
pub const APP_DIR_NAME: &str = "rusty-printer";

/// One server the client knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEntry {
    /// The name the client calls this server by. It is what the user types on the command
    /// line, so it is short and without spaces.
    pub name: String,
    /// The address of the server, as `host` or `host:port`.
    pub address: String,
    /// The fingerprint of the certificate of the server, in hex without colons.
    ///
    /// It is empty until the client pairs, and it is the thing the client pins: a server that
    /// shows another certificate later is refused (BLUEPRINT §5.2).
    #[serde(default)]
    pub fingerprint: String,
    /// The token of the client on this server.
    ///
    /// It is empty until the client pairs.
    #[serde(default)]
    pub token: String,
    /// The identity of the server, as the server says it.
    #[serde(default)]
    pub server_id: String,
}

impl ServerEntry {
    /// A server that is known but not paired yet.
    pub fn new(name: impl Into<String>, address: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            address: address.into(),
            fingerprint: String::new(),
            token: String::new(),
            server_id: String::new(),
        }
    }

    /// Whether the client has paired with this server.
    pub fn is_paired(&self) -> bool {
        !self.token.is_empty() && !self.fingerprint.is_empty()
    }
}

/// The PIN of one profile of one server.
///
/// The PIN belongs to the profile, not to the server (D2). The client asks for it when the
/// profile is installed, and it sends it with every job of that profile, because the server
/// checks it on every job.
///
/// The PIN is in this file, and the folder of the file is for the service account only. The
/// file already has the token of the client in it, and the token is worth more than the PIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePin {
    /// The name of the server the profile is on.
    pub server: String,
    /// The identity of the profile.
    pub profile_id: String,
    /// The PIN itself.
    pub pin: String,
}

impl ProfilePin {
    /// A PIN of a profile.
    pub fn new(server: impl Into<String>, profile_id: impl Into<String>, pin: impl Into<String>) -> Self {
        Self {
            server: server.into(),
            profile_id: profile_id.into(),
            pin: pin.into(),
        }
    }
}

/// The whole configuration of the client.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// The servers the client knows.
    #[serde(default)]
    pub servers: Vec<ServerEntry>,
    /// The server the commands use when the user does not name one.
    #[serde(default)]
    pub default_server: String,
    /// The PINs of the profiles that were installed.
    #[serde(default)]
    pub pins: Vec<ProfilePin>,
}

impl Config {
    /// The server with that name.
    pub fn server(&self, name: &str) -> Option<&ServerEntry> {
        self.servers.iter().find(|entry| entry.name == name)
    }

    /// The server with that name, ready to be changed.
    pub fn server_mut(&mut self, name: &str) -> Option<&mut ServerEntry> {
        self.servers.iter_mut().find(|entry| entry.name == name)
    }

    /// The server a command should use: the one that is named, or the default one.
    pub fn pick(&self, name: Option<&str>) -> Option<&ServerEntry> {
        match name {
            Some(name) => self.server(name),
            None => {
                if self.default_server.is_empty() {
                    self.servers.first()
                } else {
                    self.server(&self.default_server)
                }
            }
        }
    }

    /// The PIN of a profile of a server.
    pub fn pin_of(&self, server: &str, profile_id: &str) -> Option<&ProfilePin> {
        self.pins
            .iter()
            .find(|p| p.server == server && p.profile_id == profile_id)
    }

    /// The PIN of a profile of a server, ready to be changed.
    pub fn pin_of_mut(&mut self, server: &str, profile_id: &str) -> Option<&mut ProfilePin> {
        self.pins
            .iter_mut()
            .find(|p| p.server == server && p.profile_id == profile_id)
    }

    /// Put the PIN of a profile in the list, or change the one that is there.
    pub fn put_pin(&mut self, pin: ProfilePin) {
        match self.pin_of_mut(&pin.server, &pin.profile_id) {
            Some(existing) => *existing = pin,
            None => self.pins.push(pin),
        }
    }

    /// Take the PIN of a profile out of the list.
    pub fn remove_pin(&mut self, server: &str, profile_id: &str) {
        self.pins
            .retain(|p| !(p.server == server && p.profile_id == profile_id));
    }

    /// Put a server in the list, or change the one that has the same name.
    pub fn put(&mut self, entry: ServerEntry) {
        match self.server_mut(&entry.name) {
            Some(existing) => *existing = entry,
            None => self.servers.push(entry),
        }
    }
}

/// The name of this machine.
///
/// It is what the client tells the server it is, so the admin of the server can tell the
/// clients apart.
pub fn local_hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "rusty-printer-client".to_string())
}

/// Where the configuration of the client lives.
///
/// On Windows it is the folder of the program data, because the client runs as a service.
/// Everywhere else it is the folder of the configuration of the user.
pub fn default_config_path() -> PathBuf {
    if cfg!(windows) {
        let base = writable_base_dir();
        // The name of the folder is the same as the one of the server, in the same small
        // letters. Windows does not tell the small letters from the big ones, so the two
        // programs are in the same folder of the program data and not in two.
        base.join(APP_DIR_NAME).join("client").join("client.toml")
    } else {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
            });
        base.join("rusty-printer").join("client.toml")
    }
}

/// Where the documents wait to be printed.
///
/// On Windows it is in the folder of the program data, next to the configuration:
///
/// ```text
/// %ProgramData%\rusty-printer\client\spool\<profile_id>\out.pdf
/// ```
///
/// Everywhere else it is in the folder of the data of the user.
pub fn default_spool_root() -> PathBuf {
    if cfg!(windows) {
        let base = writable_base_dir();
        base.join(APP_DIR_NAME).join("client").join("spool")
    } else {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".local")
                    .join("share")
            });
        base.join("rusty-printer").join("client").join("spool")
    }
}


/// The folder the client keeps its things in, on Windows.
///
/// The folder of the program data belongs to the administrator, and a person who opens the
/// exe with the mouse is not an administrator most of the time. So the folder of the program
/// data is used when it can be written in, and the folder of the user is used when it
/// cannot.
fn writable_base_dir() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    if writable(&program_data) {
        return program_data;
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local);
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile).join("AppData").join("Local");
    }
    program_data
}

/// Whether a folder can be made and written in.
fn writable(path: &Path) -> bool {
    if std::fs::create_dir_all(path).is_err() {
        return false;
    }
    let probe = path.join(".rusty-printer-write-probe");
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Read the configuration, and give back an empty one when the file is not there.
pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("the configuration '{}' cannot be read: {e}", path.display()))?;
    toml::from_str(&text)
        .map_err(|e| format!("the configuration '{}' is not right: {e}", path.display()))
}

/// Write the configuration.
pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("the folder '{}' cannot be made: {e}", dir.display()))?;
    }
    let text = toml::to_string_pretty(config)
        .map_err(|e| format!("the configuration cannot be written: {e}"))?;
    std::fs::write(path, text).map_err(|e| {
        format!(
            "the configuration '{}' cannot be written: {e}",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configuration_that_is_not_there_is_an_empty_one() {
        let path = std::env::temp_dir().join("rusty-client-does-not-exist.toml");
        let config = load(&path).expect("an empty configuration");
        assert!(config.servers.is_empty());
    }

    #[test]
    fn a_server_is_put_in_the_list_and_found_again() {
        let mut config = Config::default();
        config.put(ServerEntry::new("kasir", "192.168.1.10:47631"));
        assert_eq!(config.servers.len(), 1);
        assert_eq!(
            config.server("kasir").expect("the server is there").address,
            "192.168.1.10:47631"
        );
    }

    #[test]
    fn a_server_with_the_same_name_is_changed_and_not_added_again() {
        let mut config = Config::default();
        config.put(ServerEntry::new("kasir", "192.168.1.10"));
        let mut changed = config.server("kasir").expect("the server is there").clone();
        changed.address = "192.168.1.11".to_string();
        config.put(changed);
        assert_eq!(config.servers.len(), 1);
        assert_eq!(
            config.server("kasir").expect("the server is there").address,
            "192.168.1.11"
        );
    }

    #[test]
    fn the_default_server_is_the_one_that_is_used() {
        let mut config = Config::default();
        config.put(ServerEntry::new("a", "1.1.1.1"));
        config.put(ServerEntry::new("b", "2.2.2.2"));
        config.default_server = "b".to_string();
        assert_eq!(config.pick(None).expect("a server").name, "b");
        assert_eq!(config.pick(Some("a")).expect("a server").name, "a");
    }

    #[test]
    fn without_a_default_the_first_server_is_used() {
        let mut config = Config::default();
        config.put(ServerEntry::new("a", "1.1.1.1"));
        config.put(ServerEntry::new("b", "2.2.2.2"));
        assert_eq!(config.pick(None).expect("a server").name, "a");
    }

    #[test]
    fn the_configuration_survives_a_trip_through_the_disk() {
        let dir = std::env::temp_dir().join(format!("rusty-client-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("client.toml");

        let mut config = Config::default();
        config.put(ServerEntry::new("kasir", "192.168.1.10"));
        let entry = config.server_mut("kasir").expect("the server is there");
        entry.token = "the-token".to_string();
        entry.fingerprint = "a".repeat(64);
        save(&path, &config).expect("the configuration is written");

        let back = load(&path).expect("the configuration is read");
        let entry = back.server("kasir").expect("the server is there");
        assert_eq!(entry.token, "the-token");
        assert_eq!(entry.fingerprint, "a".repeat(64));
        assert!(entry.is_paired());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_server_that_is_not_paired_yet_says_so() {
        let entry = ServerEntry::new("kasir", "192.168.1.10");
        assert!(!entry.is_paired());
    }
}
