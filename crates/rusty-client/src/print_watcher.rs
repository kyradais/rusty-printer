//! The watcher of the client that runs while the dashboard is open.
//!
//! The service of Windows watches the ports of the profiles and sends the documents to
//! the servers. But the service is not the only way to use the client: the dashboard can
//! be opened by hand, and a person who just double-clicks the program expects it to work
//! without installing a service first.
//!
//! Before, the dashboard only showed the printers and the lines, and nothing watched the
//! ports. So a document that was printed went into the spool of the profile and stayed
//! there: it never reached the server, and it never got a place in the line.
//!
//! This module is the watcher that runs next to the dashboard. It does the same work as
//! the service does, but it takes its profiles from the list of the printers that are
//! installed, and it takes them again from time to time, because a printer can be
//! installed while the dashboard is open.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rusty_proto::api::ProfileSummary;

use crate::api_client::ApiClient;
use crate::config::Config;
use crate::installed::{self, Installed};
use crate::service::{self, WatchedProfile};
use crate::spool_watcher::WatcherLoop;

/// How often the ports are looked at.
const POLL: Duration = Duration::from_millis(500);

/// How often the list of the watched profiles is brought up to date.
const REFRESH_PROFILES: Duration = Duration::from_secs(5);

/// The watcher of the client, shared between the dashboard and the tray.
pub struct PrintWatcher {
    /// The loop that does the work.
    ///
    /// The lock of it is the lock of tokio, and not the lock of the standard library,
    /// because the loop waits for the network while it is held. The lock of the standard
    /// library cannot be held while the program waits.
    loop_: tokio::sync::Mutex<WatcherLoop>,
    /// The path of the file of the printers that are installed.
    installed_path: PathBuf,
    /// The path of the configuration of the client.
    config_path: PathBuf,
    /// The root of the spool.
    #[allow(dead_code)]
    spool_root: PathBuf,
}

impl PrintWatcher {
    /// A watcher for the given paths.
    pub fn new(config_path: PathBuf, spool_root: PathBuf, installed_path: PathBuf) -> Self {
        Self {
            loop_: tokio::sync::Mutex::new(WatcherLoop::new(
                spool_root.clone(),
                Vec::new(),
                POLL,
            )),
            installed_path,
            config_path,
            spool_root,
        }
    }

    /// The profiles that are watched, with the client of the server of each one.
    ///
    /// The truth is the list of the printers that are installed: a profile that has no
    /// printer on this machine has no port, and there is nothing to watch. The options and
    /// the PIN of the profile come from the server and from the configuration of the
    /// client.
    pub async fn watched(&self) -> (Vec<WatchedProfile>, HashMap<String, ApiClient>) {
        let config = crate::config::load(&self.config_path).unwrap_or_default();
        let list = installed::load(&self.installed_path).unwrap_or_default();
        let mut clients: HashMap<String, ApiClient> = HashMap::new();
        let mut watched: Vec<WatchedProfile> = Vec::new();

        for entry in &list.printers {
            // The server of the printer is looked for. A printer that was made before the
            // field with the name of the server was there uses the first server of the
            // client.
            let server_name = if entry.server.is_empty() {
                config
                    .pick(None)
                    .map(|s| s.name.clone())
                    .unwrap_or_default()
            } else {
                entry.server.clone()
            };
            let Some(server) = config.server(&server_name) else {
                // The server of this printer is not known, so the document cannot be sent
                // anywhere. The document stays in the spool, and it goes when the server
                // is there again.
                continue;
            };
            let Some(client) = crate::commands_s07::client_of(server) else {
                continue;
            };

            // The server provides the initial defaults and the current profile name. An
            // explicit client setting takes precedence and is persisted with the installed
            // printer.
            let mut options = Default::default();
            let mut name = entry.profile_name.clone();
            if let Ok(profiles) = crate::commands_s07::profiles_of(&client).await {
                if let Some(profile) = profiles.iter().find(|p| p.id == entry.profile_id) {
                    options = profile.defaults;
                    name = profile.name.clone();
                }
            }
            if let Some(local_options) = entry.options {
                options = local_options;
            }

            watched.push(WatchedProfile {
                id: entry.profile_id.clone(),
                name,
                printer_name: entry.printer_name.clone(),
                options,
                pin: pin_of(&config, &server_name, &entry.profile_id),
            });
            clients.insert(entry.profile_id.clone(), client);
        }

        (watched, clients)
    }

    /// Run the watcher until the program stops.
    ///
    /// This is the loop of the dashboard. It never ends by itself, and it does not take
    /// anything away from the dashboard: the dashboard and the watcher are two things
    /// that run at the same time.
    pub async fn run(self: Arc<Self>) {
        let mut last_refresh = std::time::Instant::now() - REFRESH_PROFILES;

        loop {
            // The list of the watched profiles is brought up to date now and then, because
            // a printer can be installed while the dashboard is open, and it has to be
            // watched right away.
            if last_refresh.elapsed() >= REFRESH_PROFILES {
                last_refresh = std::time::Instant::now();
                let (watched, clients) = self.watched().await;
                {
                    let mut loop_ = self.loop_.lock().await;
                    loop_.set_profiles(watched);
                    for (profile_id, client) in clients {
                        loop_.set_client(profile_id, client);
                    }
                }
            }

            let results = {
                let mut loop_ = self.loop_.lock().await;
                loop_.turn().await
            };

            for (document, outcome) in results {
                let line = match outcome {
                    service::Outcome::Sent { job_id, position } => format!(
                        "the document '{}' is sent as the job {job_id}, and it is number {position} in the line",
                        document.display()
                    ),
                    service::Outcome::Waiting { why } => format!(
                        "the document '{}' is waiting: {why}",
                        document.display()
                    ),
                    service::Outcome::Refused { why } => format!(
                        "the document '{}' is refused: {why}",
                        document.display()
                    ),
                    service::Outcome::NotAPdf => format!(
                        "the document '{}' is not a PDF",
                        document.display()
                    ),
                };
                rusty_proto::runlog::line(&line);
            }

            let wait = {
                let loop_ = self.loop_.lock().await;
                loop_.next_wait()
            };
            tokio::time::sleep(wait).await;
        }
    }

    /// The documents that are waiting to be sent.
    pub async fn waiting_documents(&self) -> Vec<PathBuf> {
        let loop_ = self.loop_.lock().await;
        loop_.waiting_documents()
    }
}

/// The PIN of a profile, when it has one.
fn pin_of(config: &Config, server: &str, profile_id: &str) -> Option<String> {
    config
        .pins
        .iter()
        .find(|pin| pin.server == server && pin.profile_id == profile_id)
        .map(|pin| pin.pin.clone())
}

/// The names of the profiles of a server, with their options.
///
/// This is here so the tray and the dashboard can ask the same thing.
pub async fn profiles_of_server(config: &Config, server_name: &str) -> Vec<ProfileSummary> {
    let Some(server) = config.server(server_name) else {
        return Vec::new();
    };
    let Some(client) = crate::commands_s07::client_of(server) else {
        return Vec::new();
    };
    crate::commands_s07::profiles_of(&client).await.unwrap_or_default()
}

/// The printers that are installed, as the tray and the dashboard want them.
pub fn installed_list(path: &std::path::Path) -> Installed {
    installed::load(path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pin_of_a_profile_is_found() {
        let mut config = Config::default();
        config.put_pin(crate::config::ProfilePin::new("s1", "p1", "1234"));
        assert_eq!(pin_of(&config, "s1", "p1"), Some("1234".to_string()));
        assert_eq!(pin_of(&config, "s1", "p2"), None);
        assert_eq!(pin_of(&config, "s2", "p1"), None);
    }
}
