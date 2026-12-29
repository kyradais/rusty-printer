//! The list of the printers that are installed on this machine.
//!
//! The service installs one Windows printer per profile and it has to remember which printers
//! it made, so it can take them away again and so it knows where the port of a profile is.
//! That list is in a file of its own, next to the configuration:
//!
//! ```text
//! %ProgramData%\rusty-printer\client\client.json
//! ```
//!
//! **The file holds the name of the printer and the path of the port.** The name of the printer
//! is the one Windows knows it by, and the path of the port is the file the driver writes. The
//! token of the client is not in this file: that one is in `client.toml`, and only there.

use std::path::{Path, PathBuf};

use rusty_proto::options::PrintOptions;
use serde::{Deserialize, Serialize};

/// One printer that the service installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledEntry {
    /// The identity of the profile on the server.
    pub profile_id: String,
    /// The name of the profile on the server.
    pub profile_name: String,
    /// The name of the printer in Windows.
    ///
    /// It is the exact name the service used when it made the printer, and it is the exact
    /// name that is used to take it away again.
    pub printer_name: String,
    /// The path of the file the driver writes. That is the name of the port.
    pub port_path: String,
    /// The name of the server the profile is on.
    ///
    /// It is there so the line of the profile can be asked for that server, and it is empty
    /// for the printers that were made before this field was there.
    #[serde(default)]
    pub server: String,
    /// Client-managed print defaults for this installed profile.
    ///
    /// `None` keeps the server's profile defaults for records created by older clients.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<PrintOptions>,
}

impl InstalledEntry {
    /// A printer that was installed.
    pub fn new(
        profile_id: impl Into<String>,
        profile_name: impl Into<String>,
        printer_name: impl Into<String>,
        port_path: impl Into<String>,
    ) -> Self {
        Self {
            profile_id: profile_id.into(),
            profile_name: profile_name.into(),
            printer_name: printer_name.into(),
            port_path: port_path.into(),
            server: String::new(),
            options: None,
        }
    }

    /// The same printer, but with the name of its server.
    pub fn on_server(mut self, server: impl Into<String>) -> Self {
        self.server = server.into();
        self
    }

    /// Use client-managed print defaults for the profile.
    pub fn with_options(mut self, options: PrintOptions) -> Self {
        self.options = Some(options);
        self
    }
}

/// The printers that are installed on this machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    /// The printers.
    #[serde(default)]
    pub printers: Vec<InstalledEntry>,
}

impl Installed {
    /// The printer of a profile.
    pub fn of_profile(&self, profile_id: &str) -> Option<&InstalledEntry> {
        self.printers.iter().find(|p| p.profile_id == profile_id)
    }

    /// The printer of a profile, ready to be changed.
    pub fn of_profile_mut(&mut self, profile_id: &str) -> Option<&mut InstalledEntry> {
        self.printers
            .iter_mut()
            .find(|p| p.profile_id == profile_id)
    }

    /// Put a printer in the list, or change the one of the same profile.
    pub fn put(&mut self, entry: InstalledEntry) {
        match self.of_profile_mut(&entry.profile_id) {
            Some(existing) => *existing = entry,
            None => self.printers.push(entry),
        }
    }

    /// Take the printer of a profile out of the list.
    pub fn remove(&mut self, profile_id: &str) -> Option<InstalledEntry> {
        let index = self
            .printers
            .iter()
            .position(|p| p.profile_id == profile_id)?;
        Some(self.printers.remove(index))
    }
}

/// Where the list of the printers lives.
///
/// It is next to the configuration of the client.
pub fn default_installed_path() -> PathBuf {
    let base = crate::config::default_config_path();
    match base.parent() {
        Some(dir) => dir.join("client.json"),
        None => PathBuf::from("client.json"),
    }
}

/// Read the list, and give back an empty one when the file is not there.
pub fn load(path: &Path) -> Result<Installed, String> {
    if !path.exists() {
        return Ok(Installed::default());
    }
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "the list of the printers '{}' cannot be read: {e}",
            path.display()
        )
    })?;
    serde_json::from_str(&text).map_err(|e| {
        format!(
            "the list of the printers '{}' is not right: {e}",
            path.display()
        )
    })
}

/// Write the list.
pub fn save(path: &Path, installed: &Installed) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("the folder '{}' cannot be made: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(installed)
        .map_err(|e| format!("the list of the printers cannot be written: {e}"))?;
    std::fs::write(path, text).map_err(|e| {
        format!(
            "the list of the printers '{}' cannot be written: {e}",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_printer_is_put_in_the_list_and_found_again() {
        let mut installed = Installed::default();
        installed.put(InstalledEntry::new(
            "p1",
            "Kasir",
            "rusty-printer Kasir",
            "/spool/p1/out.pdf",
        ));
        assert_eq!(installed.printers.len(), 1);
        let entry = installed.of_profile("p1").expect("the printer is there");
        assert_eq!(entry.printer_name, "rusty-printer Kasir");
        assert_eq!(entry.port_path, "/spool/p1/out.pdf");
    }

    #[test]
    fn a_printer_of_the_same_profile_is_changed_and_not_added_again() {
        let mut installed = Installed::default();
        installed.put(InstalledEntry::new(
            "p1",
            "Kasir",
            "rusty-printer Kasir",
            "/spool/p1/out.pdf",
        ));
        installed.put(InstalledEntry::new(
            "p1",
            "Kasir",
            "rusty-printer Kasir 2",
            "/spool/p1/out.pdf",
        ));
        assert_eq!(installed.printers.len(), 1);
        assert_eq!(
            installed.of_profile("p1").unwrap().printer_name,
            "rusty-printer Kasir 2"
        );
    }

    #[test]
    fn a_printer_can_be_taken_out_of_the_list() {
        let mut installed = Installed::default();
        installed.put(InstalledEntry::new(
            "p1",
            "Kasir",
            "rusty-printer Kasir",
            "/spool/p1/out.pdf",
        ));
        let removed = installed.remove("p1").expect("the printer was there");
        assert_eq!(removed.profile_id, "p1");
        assert!(installed.printers.is_empty());
        assert!(installed.remove("p1").is_none());
    }

    #[test]
    fn the_list_survives_a_trip_through_the_disk() {
        let dir = std::env::temp_dir().join(format!("rusty-installed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("client.json");

        let mut installed = Installed::default();
        installed.put(InstalledEntry::new(
            "p1",
            "Kasir",
            "rusty-printer Kasir",
            "/spool/p1/out.pdf",
        ));
        save(&path, &installed).expect("the list is written");

        let back = load(&path).expect("the list is read");
        assert_eq!(back.printers.len(), 1);
        assert_eq!(
            back.of_profile("p1").unwrap().printer_name,
            "rusty-printer Kasir"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_that_is_not_there_is_an_empty_one() {
        let path = std::env::temp_dir().join("rusty-installed-does-not-exist.json");
        let installed = load(&path).expect("an empty list");
        assert!(installed.printers.is_empty());
    }

    #[test]
    fn the_token_is_not_in_the_list_of_the_printers() {
        // The list is written as JSON, and the field of the token is not there at all.
        let installed = Installed::default();
        let text = serde_json::to_string(&installed).unwrap();
        assert!(!text.contains("token"), "{text}");
    }

    #[test]
    fn older_installed_records_keep_using_server_defaults() {
        let text = r#"{"printers":[{"profile_id":"p1","profile_name":"Kasir","printer_name":"Rusty Kasir","port_path":"C:\\spool\\p1\\out.pdf"}]}"#;
        let installed: Installed = serde_json::from_str(text).expect("legacy record parses");
        assert_eq!(installed.printers[0].options, None);
    }
}
