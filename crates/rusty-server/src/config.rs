//! The configuration of the server.
//!
//! The configuration is a folder on the disk, not a file of settings that has to be written by
//! hand: the server makes the folder, and the admin changes it with the command line. The only
//! thing that is read from a file is the settings of the server itself, and it is optional.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use rusty_proto::DEFAULT_API_PORT;

/// The name of the folder of the server inside the data folder of Windows.
pub const APP_DIR_NAME: &str = "rusty-printer";

/// The settings of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The folder where the database, the certificate and the spool live.
    pub data_dir: PathBuf,
    /// The address the API listens on.
    pub listen: SocketAddr,
    /// The name of the server, as the clients see it.
    pub name: String,
    /// How many wrong PINs are allowed from one address before it is locked out.
    pub max_pair_failures: u32,
    /// How long an address stays locked out, in seconds.
    pub lockout_seconds: u64,
    /// The largest body the API takes, in bytes.
    pub max_body_bytes: usize,
    /// The port of the discovery of the servers, on UDP.
    pub discovery_port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
            listen: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), DEFAULT_API_PORT),
            name: "rusty-printer".to_string(),
            max_pair_failures: 5,
            lockout_seconds: 300,
            max_body_bytes: 100 * 1024 * 1024,
            discovery_port: crate::discovery::DISCOVERY_PORT,
        }
    }
}

impl Config {
    /// Make a configuration with a folder of the given path.
    pub fn with_data_dir(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            ..Self::default()
        }
    }

    /// The file of the database.
    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("rusty-printer.db")
    }

    /// The folder where the certificate of the server lives.
    pub fn tls_dir(&self) -> PathBuf {
        self.data_dir.join("tls")
    }

    /// The file of the certificate.
    pub fn certificate_path(&self) -> PathBuf {
        self.tls_dir().join("cert.pem")
    }

    /// The file of the key of the certificate.
    pub fn key_path(&self) -> PathBuf {
        self.tls_dir().join("key.pem")
    }

    /// The file of the settings of the server.
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("server.toml")
    }

    /// The folder where the documents of the jobs live.
    pub fn spool_dir(&self) -> PathBuf {
        self.data_dir.join("spool")
    }

    /// Make the folders of the server, when they are not there yet.
    pub fn make_dirs(&self) -> std::io::Result<()> {
        for dir in [&self.data_dir, &self.tls_dir(), &self.spool_dir()] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

/// The folder where the server keeps its data.
///
/// On Windows that is `%ProgramData%\rusty-printer`, because the server runs as a service and
/// needs a place that every account of the machine can read. Everywhere else it is
/// `$XDG_DATA_HOME/rusty-printer`, and it falls back to `~/.local/share/rusty-printer`.
///
/// The folder of the program data belongs to the administrator. A person who takes the zip
/// and opens the exe is not an administrator most of the time, and the folder cannot be made
/// then. So the folder of the user is used then, and the server says where it keeps its
/// data, so a person knows.
pub fn default_data_dir() -> PathBuf {
    let wanted = preferred_data_dir();
    if is_writable_dir(&wanted) {
        return wanted;
    }
    let fallback = user_data_dir();
    if is_writable_dir(&fallback) {
        return fallback;
    }
    wanted
}

/// Choose the data folder for a Windows Service installation without abandoning an existing
/// database from the interactive server.
pub fn service_data_dir() -> PathBuf {
    existing_data_dir(preferred_data_dir(), user_data_dir())
}

fn existing_data_dir(preferred: PathBuf, fallback: PathBuf) -> PathBuf {
    if Config::with_data_dir(&preferred).database_path().exists() {
        return preferred;
    }
    if Config::with_data_dir(&fallback).database_path().exists() {
        return fallback;
    }
    preferred
}

/// The folder of the program data, the one that is wanted first.
fn preferred_data_dir() -> PathBuf {
    if cfg!(windows) {
        if let Ok(program_data) = std::env::var("ProgramData") {
            if !program_data.is_empty() {
                return PathBuf::from(program_data).join(APP_DIR_NAME);
            }
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join(APP_DIR_NAME);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_DIR_NAME);
        }
    }
    PathBuf::from(APP_DIR_NAME)
}

/// The folder of the user, which everybody can write in.
fn user_data_dir() -> PathBuf {
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.is_empty() {
                return PathBuf::from(local).join(APP_DIR_NAME);
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile)
                    .join("AppData")
                    .join("Local")
                    .join(APP_DIR_NAME);
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_DIR_NAME);
        }
    }
    PathBuf::from(APP_DIR_NAME)
}

/// The settings that are read from the file of the server.
///
/// Everything in here is optional. A file that is not there is not a fault: the server runs with
/// the defaults, and the admin changes the things that need changing with the command line.
#[derive(Debug, Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct FileSettings {
    /// The name of the server.
    name: Option<String>,
    /// The port of the API.
    port: Option<u16>,
    /// The address the API listens on. It is `0.0.0.0` by default, so the server is reachable
    /// from the network.
    bind: Option<IpAddr>,
    /// How many wrong PINs are allowed from one address before it is locked out.
    max_pair_failures: Option<u32>,
    /// How long an address stays locked out, in seconds.
    lockout_seconds: Option<u64>,
}

/// Read the settings of the server from its folder and put them on top of the defaults.
///
/// The file is optional, and a file that cannot be read is a fault that is said out loud: a
/// server that silently runs with other settings than the admin wrote is worse than a server
/// that refuses to start.
pub fn load(config: &mut Config) -> Result<(), String> {
    let path = config.settings_path();
    if !path.exists() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("the settings '{}' cannot be read: {e}", path.display()))?;
    let settings: FileSettings = toml::from_str(&text)
        .map_err(|e| format!("the settings '{}' are not right: {e}", path.display()))?;

    if let Some(name) = settings.name {
        config.name = name;
    }
    if let Some(bind) = settings.bind {
        config.listen = SocketAddr::new(bind, config.listen.port());
    }
    if let Some(port) = settings.port {
        config.listen = SocketAddr::new(config.listen.ip(), port);
    }
    if let Some(failures) = settings.max_pair_failures {
        config.max_pair_failures = failures;
    }
    if let Some(seconds) = settings.lockout_seconds {
        config.lockout_seconds = seconds;
    }
    Ok(())
}

/// Write the settings of the server to its folder.
pub fn save(config: &Config) -> Result<(), String> {
    let path = config.settings_path();
    let settings = FileSettings {
        name: Some(config.name.clone()),
        port: Some(config.listen.port()),
        bind: Some(config.listen.ip()),
        max_pair_failures: Some(config.max_pair_failures),
        lockout_seconds: Some(config.lockout_seconds),
    };
    let text = toml::to_string_pretty(&settings)
        .map_err(|e| format!("the settings cannot be written: {e}"))?;
    std::fs::create_dir_all(config.data_dir.join("")).map_err(|e| {
        format!(
            "the folder '{}' cannot be made: {e}",
            config.data_dir.display()
        )
    })?;
    std::fs::write(&path, text)
        .map_err(|e| format!("the settings '{}' cannot be written: {e}", path.display()))
}

/// The name of the machine, as the certificate wants it.
pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "localhost".to_string())
}

/// The addresses of the machine that a client can reach it on.
///
/// The loopback and the addresses that are not for anybody are left out: a certificate with
/// those in it says nothing useful.
pub fn local_addresses() -> Vec<IpAddr> {
    let mut out = vec![IpAddr::V4(Ipv4Addr::LOCALHOST)];
    let Ok(interfaces) = getifaddrs::getifaddrs() else {
        return out;
    };
    for interface in interfaces {
        if !interface.flags.contains(getifaddrs::InterfaceFlags::UP) {
            continue;
        }
        let ip = match interface.address {
            getifaddrs::Address::V4(a) => IpAddr::V4(a.address),
            getifaddrs::Address::V6(a) => IpAddr::V6(a.address),
            getifaddrs::Address::Mac(_) => continue,
        };
        if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
            continue;
        }
        out.push(ip);
    }
    out.sort();
    out.dedup();
    out
}

/// Whether the path is a folder that can hold the data of the server.
pub fn is_writable_dir(path: &Path) -> bool {
    std::fs::create_dir_all(path).is_ok() && std::fs::metadata(path).is_ok_and(|m| m.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paths_are_inside_the_data_folder() {
        let config = Config::with_data_dir("/tmp/rusty-test");
        assert_eq!(
            config.database_path(),
            PathBuf::from("/tmp/rusty-test/rusty-printer.db")
        );
        assert_eq!(
            config.certificate_path(),
            PathBuf::from("/tmp/rusty-test/tls/cert.pem")
        );
        assert_eq!(
            config.key_path(),
            PathBuf::from("/tmp/rusty-test/tls/key.pem")
        );
        assert_eq!(config.spool_dir(), PathBuf::from("/tmp/rusty-test/spool"));
    }

    #[test]
    fn service_install_keeps_an_existing_interactive_database() {
        let root = std::env::temp_dir().join(format!("rusty-service-data-{}", std::process::id()));
        let preferred = root.join("program-data");
        let fallback = root.join("user-data");
        std::fs::create_dir_all(&fallback).expect("the fallback folder is made");
        std::fs::write(
            Config::with_data_dir(&fallback).database_path(),
            b"existing database",
        )
        .expect("the existing database is made");

        assert_eq!(
            existing_data_dir(preferred.clone(), fallback.clone()),
            fallback
        );

        std::fs::create_dir_all(&preferred).expect("the preferred folder is made");
        std::fs::write(
            Config::with_data_dir(&preferred).database_path(),
            b"preferred database",
        )
        .expect("the preferred database is made");
        assert_eq!(existing_data_dir(preferred.clone(), fallback), preferred);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_default_port_is_the_one_of_the_blueprint() {
        assert_eq!(Config::default().listen.port(), DEFAULT_API_PORT);
        assert_eq!(DEFAULT_API_PORT, 47631);
    }

    #[test]
    fn the_settings_are_read_when_they_are_there() {
        let dir = std::env::temp_dir().join(format!("rusty-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut config = Config::with_data_dir(&dir);
        config.make_dirs().expect("the folders are made");

        std::fs::write(
            config.settings_path(),
            "name = \"Kantor\"\nport = 50000\nmax_pair_failures = 3\n",
        )
        .expect("the settings are written");

        load(&mut config).expect("the settings are read");
        assert_eq!(config.name, "Kantor");
        assert_eq!(config.listen.port(), 50000);
        assert_eq!(config.max_pair_failures, 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_settings_file_that_is_not_there_is_not_a_fault() {
        let mut config = Config::with_data_dir("/tmp/rusty-does-not-exist");
        load(&mut config).expect("no file is no fault");
    }

    #[test]
    fn a_settings_file_that_is_wrong_is_said_out_loud() {
        let dir = std::env::temp_dir().join(format!("rusty-cfg-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut config = Config::with_data_dir(&dir);
        config.make_dirs().expect("the folders are made");
        std::fs::write(config.settings_path(), "name = \n").expect("the settings are written");

        let answer = load(&mut config);
        assert!(answer.is_err(), "a broken settings file must be an error");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_loopback_is_always_a_name_of_the_certificate() {
        let addresses = local_addresses();
        assert!(
            addresses.contains(&IpAddr::V4(Ipv4Addr::LOCALHOST)),
            "the loopback must be there: {addresses:?}"
        );
    }
}
