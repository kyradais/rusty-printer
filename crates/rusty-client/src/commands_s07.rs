//! The commands of the client service: the printers of the profiles, and the service itself.
//!
//! These are the commands of BLUEPRINT §5.6:
//!
//! ```text
//! rusty-client install-profile <server> <profile> --name "rusty-printer Kasir"
//! rusty-client remove-profile <server> <profile>
//! rusty-client service run
//! rusty-client service install
//! rusty-client service uninstall
//! ```
//!
//! **The installation of a printer is done by the service, and the service runs elevated.** The
//! tray never makes a printer itself, because the print system of Windows asks for the rights
//! of an administrator for that.
//!
//! **The service never touches the printers of the user.** It only makes and takes away the
//! printers whose name begins with `rusty-printer`, and it only does that for the profiles it
//! installed, which are written down in `client.json`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::api_client::ApiClient;
use crate::config::{self, Config};
use crate::installed::{self, Installed, InstalledEntry};
use crate::installer;
use crate::service::watched_profiles;
use crate::spool_watcher::WatcherLoop;
use rusty_proto::api::{ProfileSummary, ProfilesResponse};

/// The name of the Windows service.
pub const SERVICE_NAME: &str = "rusty-printer-client";

/// The file where the service writes what it does.
///
/// The service runs as the local system and its output on the screen goes to the log of the
/// Service Control Manager of Windows, where a person cannot read it. So the service writes
/// its own lines in a file of its own, next to the configuration.
fn log_path(args: &[String]) -> PathBuf {
    match option(args, "--log") {
        Some(path) => PathBuf::from(path),
        None => config::default_config_path()
            .parent()
            .map(|folder| folder.join("client.log"))
            .unwrap_or_else(|| PathBuf::from("client.log")),
    }
}

/// Write one line in the log of the service, and show it too.
///
/// The text is written in the file of the log first, because a service of Windows has no
/// screen: the standard output of a service is not there, and `println!` panics when it
/// cannot write. A panic kills the service, and the manager of Windows then says that the
/// service did not answer in time, and the error is 1053. So the text is written in the
/// file of the log, and the standard output is only written when it is there.
fn say_to_log(log: &mut Option<std::fs::File>, text: &str) {
    if let Some(file) = log.as_mut() {
        use std::io::Write;
        let _ = writeln!(file, "{text}");
        let _ = file.flush();
    }
    use std::io::Write;
    let out = std::io::stdout();
    let mut handle = out.lock();
    let _ = writeln!(handle, "{text}");
    let _ = handle.flush();
}

/// How often the ports are looked at by the service.
pub const DEFAULT_POLL: Duration = Duration::from_millis(500);

/// The value of a named option of the command line.
///
/// The client has this in two places already, and a third one here would be a third copy of
/// the same thing. So it is taken from the crate itself when it is there.
pub fn option(args: &[String], name: &str) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == name {
            return args.get(index + 1).cloned();
        }
        if let Some(rest) = args[index].strip_prefix(&format!("{name}=")) {
            return Some(rest.to_string());
        }
        index += 1;
    }
    None
}

/// The value of an option of the command line that has to be there.
pub fn need_option(args: &[String], name: &str) -> Result<String, String> {
    option(args, name).ok_or_else(|| format!("the option '{name}' is needed"))
}

/// The word that is not an option and not the value of an option.
pub fn positional(args: &[String], index: usize) -> Option<String> {
    let mut seen = 0;
    let mut i = 0;
    while i < args.len() {
        if args[i].starts_with("--") {
            // The value of an option is the word after it, and it is not a word of its own.
            i += 2;
            continue;
        }
        if seen == index {
            return Some(args[i].clone());
        }
        seen += 1;
        i += 1;
    }
    None
}

/// The path of the configuration of the client.
pub fn config_path(args: &[String]) -> PathBuf {
    match option(args, "--config") {
        Some(path) => PathBuf::from(path),
        None => config::default_config_path(),
    }
}

/// The root of the spool.
pub fn spool_root(args: &[String]) -> PathBuf {
    match option(args, "--spool") {
        Some(path) => PathBuf::from(path),
        None => config::default_spool_root(),
    }
}

/// The path of the list of the installed printers.
pub fn installed_path(args: &[String]) -> PathBuf {
    match option(args, "--installed") {
        Some(path) => PathBuf::from(path),
        None => installed::default_installed_path(),
    }
}

/// The client of the API of a server, from the configuration.
pub fn client_for(config: &Config, name: Option<&str>) -> Result<ApiClient, String> {
    let entry = config
        .pick(name)
        .ok_or_else(|| "there is no server in the configuration".to_string())?;
    let (host, port) = split_address(&entry.address);
    Ok(ApiClient::new(host, port, entry.fingerprint.clone()).with_token(entry.token.clone()))
}

/// The host and the port of an address.
///
/// The port is the one of the API of the server when the address does not carry one.
pub fn split_address(address: &str) -> (String, u16) {
    const DEFAULT_PORT: u16 = 47631;
    // An address of IPv6 has more than one colon in it, so the last colon is not the one of
    // the port. The address is then kept whole, and the default port is used.
    if address.matches(':').count() > 1 {
        return (address.to_string(), DEFAULT_PORT);
    }
    match address.rsplit_once(':') {
        Some((host, port)) => match port.parse::<u16>() {
            Ok(port) => (host.to_string(), port),
            Err(_) => (address.to_string(), DEFAULT_PORT),
        },
        None => (address.to_string(), DEFAULT_PORT),
    }
}

/// The profiles of a server.
pub async fn profiles_of(client: &ApiClient) -> Result<Vec<ProfileSummary>, String> {
    let text = client
        .call_json("GET", "/api/v1/profiles", None, &[])
        .await
        .map_err(|e| format!("the profiles cannot be read: {e}"))?;
    let answer: ProfilesResponse =
        serde_json::from_str(&text).map_err(|e| format!("the answer is not right: {e}"))?;
    Ok(answer.profiles)
}

/// Ask the server whether the PIN of a profile is the right one.
///
/// It is asked before the printer of the profile is installed, so a wrong PIN is said at
/// once and not at the first print.
pub async fn check_profile_pin(
    client: &ApiClient,
    profile_id: &str,
    pin: &str,
) -> Result<bool, String> {
    let (status, raw) = client
        .call(
            "POST",
            &format!("/api/v1/profiles/{profile_id}/check-pin"),
            None,
            &[(crate::api_client::PROFILE_PIN_HEADER, pin.to_string())],
        )
        .await
        .map_err(|e| format!("the PIN cannot be checked: {e}"))?;
    if status == 401 {
        return Ok(false);
    }
    if !(200..300).contains(&status) {
        let text = String::from_utf8_lossy(&raw).to_string();
        return Err(format!("the PIN cannot be checked: the server answered {status}: {text}"));
    }
    Ok(true)
}

/// The line of a profile on the server.
///
/// It says how many documents are waiting for that profile, and it says whether the profile
/// is turned off on the server. A profile that is turned off cannot be used to print, and
/// the person sees that in the dashboard and in the tray.
pub async fn queue_of(client: &ApiClient, profile_id: &str) -> Result<ProfileQueue, String> {
    let text = client
        .call_json(
            "GET",
            &format!("/api/v1/profiles/{profile_id}/jobs"),
            None,
            &[],
        )
        .await
        .map_err(|e| format!("the line of the profile cannot be read: {e}"))?;
    let answer: ProfileQueue =
        serde_json::from_str(&text).map_err(|e| format!("the answer is not right: {e}"))?;
    Ok(answer)
}

/// The line of one profile on the server.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ProfileQueue {
    /// The identity of the profile.
    pub profile_id: String,
    /// The name of the profile.
    pub profile_name: String,
    /// Whether the profile is turned on on the server.
    pub enabled: bool,
    /// How many documents are waiting.
    pub waiting: usize,
}

/// The host of an address, without the port.
pub fn host_of(address: &str) -> String {
    let (host, _) = split_address(address);
    host
}

/// The name of the server in the configuration that a command uses.
///
/// It is the name that was given on the command line, or the default server, or the first
/// one. It is the name the PIN of a profile is written down with, so it has to be the same
/// name every time.
pub fn server_name_of(config: &Config, named: Option<&str>) -> String {
    match named {
        Some(name) => name.to_string(),
        None => config
            .pick(None)
            .map(|entry| entry.name.clone())
            .unwrap_or_default(),
    }
}

/// The name of the printer of a profile on this machine.
///
/// The name is `[IP]-[ProfileName]-Rusty`, for example `192.168.1.10-Kasir-Rusty` (D3).
///
/// When the name is taken already, it gets a number on the end: `-1`, `-2`, and so on.
/// Windows refuses two printers with the same name, so the number is what makes the second
/// one possible at all.
pub fn printer_name_for(ip: &str, profile_name: &str, taken: &[String]) -> String {
    let base = format!("{ip}-{profile_name}-Rusty");
    if !taken.iter().any(|name| name.eq_ignore_ascii_case(&base)) {
        return base;
    }
    for number in 1..1000 {
        let candidate = format!("{base}-{number}");
        if !taken.iter().any(|name| name.eq_ignore_ascii_case(&candidate)) {
            return candidate;
        }
    }
    format!("{base}-{}", crate::installer::PRINTER_NAME_PREFIX.len())
}

/// Install the printer of a profile.
///
/// The printer appears in *Printers & scanners* (Windows 11) and in *Devices and Printers*
/// (Windows 10), and in the list of printers of every application. The user prints to it as
/// to any other printer, and the service takes the document out of the port and sends it to
/// the server.
pub async fn install_profile(args: &[String]) -> Result<(), String> {
    let path = config_path(args);
    let config = config::load(&path)?;

    // The command line of BLUEPRINT §5.6 is `install-profile <server> <profile>`. The name of
    // the server may also be given with the option `--server`, and then the first word is the
    // profile.
    let server = option(args, "--server");
    let (server, profile_id) = match server {
        Some(name) => (
            name,
            positional(args, 0)
                .ok_or_else(|| "the profile is needed (the id of the profile)".to_string())?,
        ),
        None => {
            let first = positional(args, 0)
                .ok_or_else(|| "the profile is needed (the id of the profile)".to_string())?;
            let second = positional(args, 1);
            match second {
                Some(profile) => (first, profile),
                // With only one word, the server is the one of the configuration that is
                // the only one, and the word is the profile.
                None => (String::new(), first),
            }
        }
    };

    // The server of the command line is the one that is named, and the one of the
    // configuration is the one that is the default.
    let named = if server.is_empty() {
        None
    } else {
        Some(server.as_str())
    };
    let client = client_for(&config, named)?;

    let profiles = profiles_of(&client).await?;
    let profile = profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| {
            format!(
                "the server '{server}' has no profile '{profile_id}'. The profiles that are there: {}",
                profiles
                    .iter()
                    .map(|p| format!("{} ({})", p.name, p.id))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;

    // A profile that is turned off on the server cannot be installed (D1). It is still
    // found, and it is still in the list, and it says why it cannot be installed.
    if !profile.enabled {
        return Err(format!(
            "the profile '{}' is turned off on the server '{}'. It cannot be installed until the admin of the server turns it on.",
            profile.name, server
        ));
    }

    // The PIN of the profile is asked for when the profile is installed (D2). A profile
    // without a PIN is installed without asking anything.
    let pin = if profile.has_pin {
        let given = match option(args, "--pin") {
            Some(pin) => pin.trim().to_string(),
            None => {
                return Err(format!(
                    "the profile '{}' has a PIN. Give it with --pin.",
                    profile.name
                ))
            }
        };
        // The server is asked whether the PIN is the right one, so a wrong PIN is said at
        // once and not at the first print.
        let ok = check_profile_pin(&client, &profile.id, &given).await?;
        if !ok {
            return Err(format!("the PIN of the profile '{}' is wrong.", profile.name));
        }
        Some(given)
    } else {
        None
    };

    // The name of the printer is `[IP]-[ProfileName]-Rusty`, and it gets a number on the
    // end when that name is taken already.
    let taken: Vec<String> = installer::list()
        .map(|printers| printers.into_iter().map(|p| p.name).collect())
        .unwrap_or_default();
    let ip = host_of(&server);
    let printer_name = match option(args, "--name") {
        Some(name) => name,
        None => printer_name_for(&ip, &profile.name, &taken),
    };

    let root = spool_root(args);
    let installed_path = installed_path(args);

    let made = installer::install(&root, &profile.id, &profile.name, &printer_name)
        .map_err(|e| format!("the printer cannot be installed: {e}"))?;

    let mut list = installed::load(&installed_path)?;
    list.put(
        InstalledEntry::new(&profile.id, &profile.name, &made.name, &made.port)
            .with_options(profile.defaults),
    );
    installed::save(&installed_path, &list)?;

    // The PIN of the profile is written down, so the service can send it with every job of
    // that profile. The file of the configuration is for the service account only.
    let mut config = config::load(&path)?;
    let server_name = server_name_of(&config, named);
    if let Some(pin) = pin {
        config.put_pin(config::ProfilePin::new(
            server_name.clone(),
            &profile.id,
            &pin,
        ));
        config::save(&path, &config)?;
    }

    println!(
        "the printer '{}' is installed for the profile '{}' of the server '{}'",
        made.name, profile.name, server
    );
    println!("the port is '{}'", made.port);
    println!(
        "print to it from any application, and the document goes to the server '{}'",
        server
    );
    Ok(())
}

/// Take the printer of a profile away.
///
/// The documents that are already in the folder of the profile are not touched: they may
/// still be waiting to be sent.
pub fn remove_profile(args: &[String]) -> Result<(), String> {
    // The command line of BLUEPRINT §5.6 is `remove-profile <server> <profile>`. The server
    // may be given with `--server`, and then the first word is the profile.
    let server_given = option(args, "--server").is_some();
    let profile_id = if server_given {
        positional(args, 0)
    } else {
        positional(args, 1).or_else(|| positional(args, 0))
    }
    .ok_or_else(|| "the profile is needed (the id of the profile)".to_string())?;
    let installed_path = installed_path(args);

    let mut list = installed::load(&installed_path)?;
    let entry = list.of_profile(&profile_id).cloned().ok_or_else(|| {
        format!("there is no printer of the profile '{profile_id}' on this machine")
    })?;

    // The printer is taken away by its exact name, and the port by its exact path, so the
    // printers of the user are never touched.
    installer::remove(&entry.printer_name, &entry.port_path)
        .map_err(|e| format!("the printer cannot be taken away: {e}"))?;
    list.remove(&profile_id);
    installed::save(&installed_path, &list)?;

    println!("the printer '{}' is taken away", entry.printer_name);
    Ok(())
}

/// The printers of rusty-printer that are on this machine.
pub fn list_printers(_args: &[String]) -> Result<(), String> {
    let printers = installer::list().map_err(|e| format!("the printers cannot be read: {e}"))?;
    if printers.is_empty() {
        println!("there is no printer of rusty-printer on this machine");
        return Ok(());
    }
    for printer in printers {
        println!("{} -> {}", printer.name, printer.port);
    }
    Ok(())
}

/// The client of a server of the configuration, if it is paired.
pub fn client_of(entry: &crate::config::ServerEntry) -> Option<ApiClient> {
    if entry.token.is_empty() || entry.fingerprint.is_empty() {
        return None;
    }
    let (host, port) = split_address(&entry.address);
    Some(ApiClient::new(host, port, entry.fingerprint.clone()).with_token(entry.token.clone()))
}

/// Run the service in the foreground.
///
/// This is the mode that the Windows service uses: it runs until it is told to stop. It is
/// also the mode that is used to try it out by hand, without installing anything.
pub async fn service_run(args: &[String]) -> Result<(), String> {
    // The log of the service is opened first of all, so that even the fault of the start is
    // written down and can be read by a person.
    let the_log = log_path(args);
    let log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&the_log)
        .ok();
    let mut log = log_file;
    // The service of Windows has its own log here, so that the steps of the service of
    // Windows itself are written down too.
    crate::windows_service::set_log_path(the_log);

    // The Service Control Manager has to be told at once that the service is alive. The
    // manager waits only a short while for that answer, and it kills the program when the
    // answer does not come. So the talk with the manager is the first thing that happens,
    // before the network is touched.
    let by_the_manager = crate::windows_service::run_as_service(SERVICE_NAME)
        .map_err(|e| format!("the service cannot be started: {e}"))?;
    if by_the_manager {
        say_to_log(
            &mut log,
            "the service is started by the service manager of Windows.",
        );
    } else {
        say_to_log(
            &mut log,
            "the service is started by hand, and not by the service manager of Windows.",
        );
    }

    let path = config_path(args);
    let config = match config::load(&path) {
        Ok(config) => config,
        Err(why) => {
            say_to_log(
                &mut log,
                &format!("the configuration cannot be read: {why}"),
            );
            return Err(why);
        }
    };
    let root = spool_root(args);

    // The profiles of every server the client knows. Every profile keeps the client of the
    // server it belongs to, so the profiles of two servers do not fight over the same token.
    //
    // The server is not always there in the moment the service starts, and a service that
    // gives up at once is a service that never runs. So the profiles are looked for again
    // and again, and the service waits.
    let mut profiles: Vec<ProfileSummary> = Vec::new();
    let mut clients: HashMap<String, ApiClient> = HashMap::new();
    let mut tries = 0;
    while profiles.is_empty() {
        profiles.clear();
        clients.clear();
        for entry in &config.servers {
            if !entry.is_paired() {
                continue;
            }
            let Some(client) = client_of(entry) else {
                continue;
            };
            match profiles_of(&client).await {
                Ok(list) => {
                    for profile in list {
                        clients.insert(profile.id.clone(), client.clone());
                        profiles.push(profile);
                    }
                }
                Err(why) => say_to_log(
                    &mut log,
                    &format!(
                        "the profiles of the server '{}' cannot be read: {why}",
                        entry.name
                    ),
                ),
            }
        }
        if profiles.is_empty() {
            tries += 1;
            say_to_log(
                &mut log,
                &format!(
                    "there is no profile to watch yet (try {tries}). The service waits for the server."
                ),
            );
            if tries >= 120 {
                return Err(
                    "there is no profile to watch. Pair with a server first, with 'rusty-client pair'."
                        .to_string(),
                );
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    let mut watched = watched_profiles(&profiles);
    let installed = installed::load(&installed_path(args))?;
    for profile in &mut watched {
        if let Some(options) = installed
            .of_profile(&profile.id)
            .and_then(|entry| entry.options)
        {
            profile.options = options;
        }
    }
    // The PIN of every profile is put in the profile that is watched, so the uploader can
    // send it with every job of that profile (D2).
    crate::service::put_pins(&mut watched, &config.pins);
    let mut watcher = WatcherLoop::new(root, watched, DEFAULT_POLL);
    for (profile_id, client) in clients {
        watcher.set_client(profile_id, client);
    }

    say_to_log(
        &mut log,
        &format!(
            "the service watches {} profiles",
            watcher.service().profiles().len()
        ),
    );

    loop {
        // The Service Control Manager asks the service to stop, and then the loop has to end.
        if crate::windows_service::must_stop() {
            say_to_log(&mut log, "the service is asked to stop.");
            break Ok(());
        }
        let results = watcher.turn().await;
        for (document, outcome) in results {
            match outcome {
                crate::service::Outcome::Sent { job_id, position } => say_to_log(
                    &mut log,
                    &format!(
                        "the document '{}' is sent as the job {job_id}, and it is number {position} in the line",
                        document.display()
                    ),
                ),
                crate::service::Outcome::Waiting { why } => say_to_log(
                    &mut log,
                    &format!("the document '{}' is waiting: {why}", document.display()),
                ),
                crate::service::Outcome::Refused { why } => say_to_log(
                    &mut log,
                    &format!("the document '{}' is refused: {why}", document.display()),
                ),
                crate::service::Outcome::NotAPdf => say_to_log(
                    &mut log,
                    &format!("the document '{}' is not a PDF", document.display()),
                ),
            }
        }
        tokio::time::sleep(watcher.next_wait()).await;
    }
}

/// Start the Windows service that is installed.
pub fn service_start(_args: &[String]) -> Result<(), String> {
    crate::windows_service::start(SERVICE_NAME)
}

/// Stop the Windows service that is running.
pub fn service_stop(_args: &[String]) -> Result<(), String> {
    crate::windows_service::stop(SERVICE_NAME)
}

/// Install the Windows service.
///
/// The service runs as the local system, and it starts by itself when the machine starts.
pub fn service_install(_args: &[String]) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("the path of this program cannot be found: {e}"))?;
    crate::windows_service::install(SERVICE_NAME, &exe.to_string_lossy())
}

/// Take the Windows service away.
pub fn service_uninstall(_args: &[String]) -> Result<(), String> {
    crate::windows_service::uninstall(SERVICE_NAME)
}

/// The state of the service.
pub fn service_status(_args: &[String]) -> Result<(), String> {
    let state = crate::windows_service::status(SERVICE_NAME)?;
    println!("the service '{SERVICE_NAME}' is {state}");
    Ok(())
}

/// The printers that are installed, from the file of the service.
pub fn installed_list(args: &[String]) -> Result<(), String> {
    let list: Installed = installed::load(&installed_path(args))?;
    if list.printers.is_empty() {
        println!("there is no printer of rusty-printer on this machine");
        return Ok(());
    }
    for entry in &list.printers {
        println!(
            "{} -> {} (profile '{}' of the server)",
            entry.printer_name, entry.port_path, entry.profile_name
        );
    }
    Ok(())
}

/// The folder of the spool, said out loud. It is useful when something has to be looked at.
pub fn show_spool(args: &[String]) -> Result<(), String> {
    let root = spool_root(args);
    println!("the spool is '{}'", root.display());
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let mut documents = Vec::new();
            if let Ok(files) = std::fs::read_dir(&path) {
                for file in files.flatten() {
                    let name = file.file_name().to_string_lossy().to_string();
                    if name.ends_with(".pdf") {
                        documents.push(name);
                    }
                }
            }
            documents.sort();
            println!(
                "  {}: {} document(s){}",
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                documents.len(),
                if documents.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", documents.join(", "))
                }
            );
        }
    }
    Ok(())
}

/// Check that a path is inside a folder.
///
/// The port of a printer has to be inside the spool of the client and nowhere else, so a name
/// that comes from outside cannot make the service write anywhere it should not.
pub fn is_inside(child: &Path, parent: &Path) -> bool {
    child.starts_with(parent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_option_is_taken_out_of_the_command_line() {
        let a = args(&["--server", "kasir", "--profile", "abc"]);
        assert_eq!(option(&a, "--server").as_deref(), Some("kasir"));
        assert_eq!(option(&a, "--profile").as_deref(), Some("abc"));
        assert_eq!(option(&a, "--nothing"), None);
    }

    #[test]
    fn an_option_can_be_given_with_an_equal_sign() {
        let a = args(&["--server=kasir"]);
        assert_eq!(option(&a, "--server").as_deref(), Some("kasir"));
    }

    #[test]
    fn a_word_that_is_not_an_option_is_a_word() {
        let a = args(&["--server", "kasir", "abc", "--name", "My printer"]);
        assert_eq!(positional(&a, 0).as_deref(), Some("abc"));
        assert_eq!(positional(&a, 1), None);
    }

    #[test]
    fn the_value_of_an_option_is_not_a_word_of_its_own() {
        let a = args(&["--server", "kasir", "abc"]);
        assert_eq!(positional(&a, 0).as_deref(), Some("abc"));
    }

    #[test]
    fn an_address_without_a_port_takes_the_default_one() {
        assert_eq!(
            split_address("192.168.1.10"),
            ("192.168.1.10".into(), 47631)
        );
    }

    #[test]
    fn an_address_with_a_port_takes_that_one() {
        assert_eq!(
            split_address("192.168.1.10:1234"),
            ("192.168.1.10".into(), 1234)
        );
    }

    #[test]
    fn a_port_that_is_not_a_number_keeps_the_whole_text() {
        assert_eq!(split_address("host:abc"), ("host:abc".into(), 47631));
    }

    #[test]
    fn a_port_that_is_only_the_address_of_an_ipv6_is_kept() {
        assert_eq!(split_address("::1"), ("::1".into(), 47631));
    }

    #[test]
    fn a_path_inside_a_folder_is_recognized() {
        let parent = Path::new("/var/spool");
        assert!(is_inside(Path::new("/var/spool/p1/out.pdf"), parent));
        assert!(!is_inside(Path::new("/etc/passwd"), parent));
        assert!(!is_inside(Path::new("/var/spool2/x"), parent));
    }

    #[test]
    fn an_option_that_is_needed_must_be_there() {
        let a = args(&[]);
        assert!(need_option(&a, "--server").is_err());
        let a = args(&["--server", "kasir"]);
        assert_eq!(need_option(&a, "--server").as_deref(), Ok("kasir"));
    }
}
