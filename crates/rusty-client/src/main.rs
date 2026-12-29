//! The command line of the client of rusty-printer.
//!
//! ```text
//! rusty-client discover
//! rusty-client pair --server kasir --address 192.168.1.10 --pin 123456
//! rusty-client servers
//! rusty-client profiles [--server kasir]
//! rusty-client send --server kasir --profile kasir <document.pdf>
//! rusty-client job --server kasir --id 12
//! rusty-client cancel --server kasir --id 12
//! ```
//!
//! The trust of the client is the fingerprint of the certificate of the server, and that
//! fingerprint is written down when the client pairs. Every call after that refuses a
//! server whose certificate is not the one that is pinned (BLUEPRINT §5.2).

use std::path::PathBuf;
use std::process::ExitCode;

use rusty_client::api_client::{ApiClient, ApiError};
use rusty_client::commands_s07;
use rusty_client::config::{self, Config, ServerEntry};
use rusty_client::discovery;
use rusty_client::pairing;
use rusty_proto::api::{JobAccepted, JobStatus, ProfilesResponse};
use rusty_proto::options::PrintOptions;

/// How many times the client tries to cancel a job that is being printed.
///
/// The wait of the server before a job of a printer that is not there is tried again grows
/// with the number of tries, so the client has to wait a good while before the job is
/// waiting again. Half a minute is enough for the first few tries.
const CANCEL_TRIES: u32 = 60;

/// How long the client waits between two tries, in milliseconds.
const CANCEL_WAIT_MS: u64 = 500;

/// The text of the help.
const HELP: &str = "\
rusty-client — the client of rusty-printer

usage:
  rusty-client                   (the same as `dashboard`: the dashboard opens and the tray comes)
  rusty-client discover
  rusty-client pair --server <name> --address <host[:port]> --pin <pin> [--client-name <name>]
  rusty-client servers
  rusty-client profiles [--server <name>]
  rusty-client send --server <name> --profile <id> <document.pdf> [--copies <n>]
  rusty-client job --server <name> --id <number>
  rusty-client cancel --server <name> --id <number>

  rusty-client install-profile <profile-id> [--server <name>] [--name \"<printer name>\"]
  rusty-client remove-profile <profile-id>
  rusty-client printers
  rusty-client installed
  rusty-client spool
  rusty-client dashboard
  rusty-client service run | install | uninstall | start | stop | status

the options:
  --config <file>   the file of the configuration. It is %ProgramData%\\rusty-printer\\client\\client.toml
                   on Windows, and ~/.config/rusty-printer/client.toml everywhere else.
                   When the folder of the program data cannot be written in, the folder of
                   the user is used instead.
  --address <host[:port]>   the address of the server. The port is 47631 when it is not given.
  --port <port>     the port of the API of the server. It is 47631 when it is not given.
  --spool <folder>  the folder of the documents that wait to be printed. It is
                   %ProgramData%\\rusty-printer\\client\\spool on Windows.
  --installed <file>  the file with the list of the printers that are on this machine. It is
                   %ProgramData%\\rusty-printer\\client.json on Windows.
  --broadcast <ip>  an address the datagram of the discovery goes to. It can be given more
                   than once. It is the broadcast address of a network, like 192.168.1.255,
                   or the address of a server, like 192.168.1.10, and then the datagram goes
                   to that one server and not as a broadcast. The global broadcast address is
                   always tried as well.
";

fn main() -> ExitCode {
    // A panic kills the program, and a service of Windows that dies is a service that is
    // not there any more. The panic is written in the log of the client, so a person can
    // read what happened. The panic is not stopped: the program still goes down, because a
    // panic means that something is not right that the program cannot fix.
    std::panic::set_hook(Box::new(|info| {
        let where_ = info
            .location()
            .map(|place| format!("{}:{}:{}", place.file(), place.line(), place.column()))
            .unwrap_or_else(|| "an unknown place".to_string());
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_string())
            .or_else(|| {
                info.payload()
                    .downcast_ref::<String>()
                    .map(|text| text.clone())
            })
            .unwrap_or_else(|| "the reason is not known".to_string());
        rusty_client::windows_service::log_panic(&format!(
            "the program fell apart at {where_}: {message}"
        ));
    }));

    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("error: the runtime cannot be made: {e}");
            return ExitCode::FAILURE;
        }
    };

    match runtime.block_on(run(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // The text is written with a writer that is not allowed to fail the program.
            // A service of Windows has no screen, and `eprintln!` panics when the standard
            // error cannot be written. A panic kills the service, and the manager of Windows
            // then says that the service did not answer in time, and the error is 1053.
            use std::io::Write;
            let out = std::io::stderr();
            let mut handle = out.lock();
            let _ = writeln!(handle, "error: {message}");
            let _ = handle.flush();
            ExitCode::FAILURE
        }
    }
}

/// Run the command line.
async fn run(args: &[String]) -> Result<(), String> {
    // The exe is opened with the mouse most of the time, and then there is no word at all.
    // The dashboard runs then, and not a text of help that closes right away.
    let Some(command) = args.first() else {
        return dashboard(&[]).await;
    };
    // The mode `cli` is what the blueprint calls it, and it is the same commands without the
    // word in front.
    let (command, rest) = if command == "cli" {
        match args.get(1) {
            Some(inner) => (inner.as_str(), &args[2..]),
            None => {
                print!("{HELP}");
                return Ok(());
            }
        }
    } else {
        (command.as_str(), &args[1..])
    };

    match command {
        "discover" => discover(rest),
        "pair" => pair(rest).await,
        "servers" => servers(rest),
        "profiles" => profiles(rest).await,
        "print" | "send" => print_job(rest).await,
        "job" => job(rest).await,
        "cancel" => cancel(rest).await,
        "install-profile" => commands_s07::install_profile(rest).await,
        "remove-profile" => commands_s07::remove_profile(rest),
        "printers" => commands_s07::list_printers(rest),
        "installed" => commands_s07::installed_list(rest),
        "spool" => commands_s07::show_spool(rest),
        "dashboard" => dashboard(rest).await,
        "service" => service(rest).await,
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("'{other}' is not a command of the client")),
    }
}

/// Run the dashboard of the client.
///
/// It opens the dashboard in the browser of the person, and it puts the icon of the tray in
/// the corner of the screen. The dashboard is the door to the client while it is open, and
/// the tray is the door to the dashboard while the dashboard is closed. Nothing is lost
/// when the dashboard is closed: the profiles, the printers, the servers and the PINs are
/// all written down on the disk.
///
/// The service of Windows is the one that owns the printers. The dashboard does not touch
/// the printers by itself: it asks the service to do it, through the same code the command
/// line uses. So the dashboard can be closed and opened again as often as the person wants,
/// and the printers keep working.
async fn dashboard(args: &[String]) -> Result<(), String> {
    use std::sync::Arc;

    let config_path = commands_s07::config_path(args);
    let spool_root = commands_s07::spool_root(args);
    let installed_path = commands_s07::installed_path(args);

    // The log is opened before anything else, so every fault from now on is written down in
    // a file that a person can read. A person who opens the exe with the mouse sees a
    // window of a console that closes right away, and this file is where the reason of a
    // fault is.
    let log_path = rusty_proto::runlog::path_in(&installed_path.parent().unwrap_or(&spool_root));
    rusty_proto::runlog::open(log_path);
    rusty_proto::runlog::line("the client starts. the dashboard is coming up");

    let state = Arc::new(rusty_client::control_api::ControlState::new(
        config_path.clone(),
        spool_root.clone(),
        installed_path.clone(),
    ));

    // The watcher of the print runs next to the dashboard, so the program works without
    // the service of Windows. Before, the dashboard only showed things and nothing
    // watched the ports, so a document that was printed stayed in the spool of the
    // profile and never reached the server.
    let watcher = Arc::new(rusty_client::print_watcher::PrintWatcher::new(
        config_path,
        spool_root,
        installed_path,
    ));
    tokio::spawn(async move {
        watcher.run().await;
    });

    let router = rusty_client::control_api::router(Arc::clone(&state));

    let address = std::net::SocketAddr::from(([127, 0, 0, 1], rusty_client::control_api::CONTROL_PORT));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| format!("the dashboard cannot be opened on {address}: {e}"))?;
    let url = format!("http://127.0.0.1:{}/", rusty_client::control_api::CONTROL_PORT);
    println!("the dashboard of the client is on {url}");

    // The icon of the tray is the small door to the dashboard when the dashboard is closed.
    // The icon of the tray is a small extra. The dashboard is the door, and it opens even
    // when the icon cannot be made, or the person would be left with nothing at all and
    // would not know why.
    match rusty_client::tray::spawn(Arc::clone(&state), &url) {
        Ok(_) => {}
        Err(error) => {
            eprintln!("rusty-client: the icon of the tray cannot be made: {error}");
        }
    }
    // The dashboard opens by itself, so the person does not have to look for the address of
    // it.
    rusty_client::tray::open_in_browser(&url);

    axum::serve(listener, router)
        .await
        .map_err(|e| format!("the dashboard stops: {e}"))
}

/// The commands of the service.
///
/// The mode `service run` is what the Windows service runs, and it can also be run by hand.
async fn service(args: &[String]) -> Result<(), String> {
    let action = args.first().map(|s| s.as_str()).unwrap_or("run");
    match action {
        "run" => commands_s07::service_run(args).await,
        "install" => commands_s07::service_install(args),
        "uninstall" => commands_s07::service_uninstall(args),
        "start" => commands_s07::service_start(args),
        "stop" => commands_s07::service_stop(args),
        "status" => commands_s07::service_status(args),
        other => Err(format!(
            "'{other}' is not a thing for the service. It can be 'run', 'install', 'uninstall', 'start', 'stop' or 'status'."
        )),
    }
}

/// The value of a named option of the command line.
fn option(args: &[String], name: &str) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == name {
            return args.get(index + 1).cloned();
        }
        index += 1;
    }
    None
}

/// The first argument that is not an option.
fn positional(args: &[String]) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        if args[index].starts_with("--") {
            index += 2;
            continue;
        }
        return Some(args[index].clone());
    }
    None
}

/// The file of the configuration.
fn config_path(args: &[String]) -> PathBuf {
    match option(args, "--config") {
        Some(path) => PathBuf::from(path),
        None => config::default_config_path(),
    }
}

/// The address of the server and the port of its API.
fn address_of(args: &[String]) -> Result<(String, u16), String> {
    let port = match option(args, "--port") {
        Some(text) => text
            .parse::<u16>()
            .map_err(|_| format!("the port '{text}' is not a number"))?,
        None => 47631,
    };
    let raw = option(args, "--address")
        .ok_or_else(|| "the address of the server is needed (--address)".to_string())?;
    Ok(split_address(&raw, port))
}

/// Take the host and the port out of an address.
///
/// The address is `host` or `host:port`. The name of the host is not checked here: the
/// certificate of the server is checked against the fingerprint, and that is the trust.
fn split_address(raw: &str, default_port: u16) -> (String, u16) {
    // An address of IPv6 has more than one colon in it, so the last colon is not the one of
    // the port. The address is then kept whole, and the default port is used.
    if raw.matches(':').count() > 1 {
        return (raw.to_string(), default_port);
    }
    match raw.rsplit_once(':') {
        Some((host, port_text)) => match port_text.parse::<u16>() {
            Ok(port) => (host.to_string(), port),
            Err(_) => (raw.to_string(), default_port),
        },
        None => (raw.to_string(), default_port),
    }
}

/// Find the servers on the network.
fn discover(args: &[String]) -> Result<(), String> {
    let port = match option(args, "--port") {
        Some(text) => text
            .parse::<u16>()
            .map_err(|_| format!("the port '{text}' is not a number"))?,
        None => discovery::DISCOVERY_PORT,
    };

    // The broadcast addresses that are given by hand, one for every --broadcast.
    //
    // The global broadcast address is refused by a lot of the routers and of the firewalls,
    // and the broadcast address of the network of the machine itself, like 192.168.1.255,
    // goes through much more often.
    let mut extra: Vec<std::net::Ipv4Addr> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--broadcast" {
            index += 1;
            let text = args
                .get(index)
                .ok_or_else(|| "--broadcast wants an address".to_string())?;
            let address = text
                .parse::<std::net::Ipv4Addr>()
                .map_err(|_| format!("the address '{text}' is not a number"))?;
            extra.push(address);
        }
        index += 1;
    }

    let found = if extra.is_empty() {
        discovery::discover_on(port)
    } else {
        discovery::discover_with(port, &extra)
    }
    .map_err(|e| format!("the discovery fails: {e}"))?;
    if found.is_empty() {
        println!("no server was found on the network");
        return Ok(());
    }
    for entry in found {
        println!(
            "{}\t{}\t{}:{}",
            entry.server_id, entry.name, entry.address, entry.api_port
        );
    }
    Ok(())
}

/// Pair with a server and write down the fingerprint of its certificate.
async fn pair(args: &[String]) -> Result<(), String> {
    let name = option(args, "--server")
        .ok_or_else(|| "the name of the server is needed (--server)".to_string())?;
    let (host, port) = address_of(args)?;
    let pin = option(args, "--pin").ok_or_else(|| "the PIN is needed (--pin)".to_string())?;
    let client_name = option(args, "--client-name").unwrap_or_else(|| name.clone());

    let paired = pairing::pair(&host, port, &pin, &client_name)
        .await
        .map_err(|e| format!("the pairing fails: {e}"))?;

    let path = config_path(args);
    let mut config = config::load(&path)?;
    let mut entry = ServerEntry::new(name.clone(), format!("{host}:{port}"));
    entry.fingerprint = paired.fingerprint.clone();
    entry.token = paired.token.clone();
    entry.server_id = paired.server_id.clone();
    config.put(entry);
    if config.default_server.is_empty() {
        config.default_server = name;
    }
    config::save(&path, &config)?;

    println!("the client is paired with the server");
    println!("the certificate that is pinned: {}", paired.fingerprint);
    Ok(())
}

/// The servers the client knows.
fn servers(args: &[String]) -> Result<(), String> {
    let path = config_path(args);
    let config = config::load(&path)?;
    if config.servers.is_empty() {
        println!("the client knows no server yet");
        return Ok(());
    }
    for entry in &config.servers {
        let state = if entry.is_paired() {
            "paired"
        } else {
            "not paired"
        };
        let mark = if entry.name == config.default_server {
            "*"
        } else {
            " "
        };
        println!("{mark} {:<16} {:<24} {}", entry.name, entry.address, state);
    }
    Ok(())
}

/// The client of one server that the client knows.
fn client_for(config: &Config, args: &[String]) -> Result<ApiClient, String> {
    let name = option(args, "--server");
    let entry = config.pick(name.as_deref()).ok_or_else(|| match name {
        Some(name) => format!("the client does not know a server called '{name}'"),
        None => "the client knows no server; pair with one first".to_string(),
    })?;
    if !entry.is_paired() {
        return Err(format!(
            "the client is not paired with the server '{}' yet",
            entry.name
        ));
    }
    let (host, port) = split_address(&entry.address, 47631);
    Ok(ApiClient::new(host, port, entry.fingerprint.clone()).with_token(entry.token.clone()))
}

/// The profiles of the server.
async fn profiles(args: &[String]) -> Result<(), String> {
    let path = config_path(args);
    let config = config::load(&path)?;
    let client = client_for(&config, args)?;
    let text = client
        .call_json("GET", "/api/v1/profiles", None, &[])
        .await
        .map_err(|e| format!("the profiles cannot be read: {e}"))?;
    let answer: ProfilesResponse =
        serde_json::from_str(&text).map_err(|e| format!("the answer is not right: {e}"))?;
    for profile in &answer.profiles {
        println!(
            "{}\t{}\t{}",
            profile.id, profile.name, profile.printer_status
        );
    }
    Ok(())
}

/// Send a document to a profile.
async fn print_job(args: &[String]) -> Result<(), String> {
    let path = config_path(args);
    let config = config::load(&path)?;
    let client = client_for(&config, args)?;

    let profile =
        option(args, "--profile").ok_or_else(|| "the profile is needed (--profile)".to_string())?;
    let document = positional(args).ok_or_else(|| "the document is needed".to_string())?;
    let body = std::fs::read(&document)
        .map_err(|e| format!("the document '{document}' cannot be read: {e}"))?;
    if !body.starts_with(b"%PDF") {
        return Err(format!(
            "the document '{document}' is not a PDF, and the server does not change it"
        ));
    }

    let mut options = PrintOptions::default();
    if let Some(copies) = option(args, "--copies") {
        options.copies = copies
            .parse::<u32>()
            .map_err(|_| format!("the number of copies '{copies}' is not a number"))?;
    }
    options
        .validate()
        .map_err(|e| format!("the options are not right: {e}"))?;
    let options_text = serde_json::to_string(&options)
        .map_err(|e| format!("the options cannot be written: {e}"))?;

    let name = PathBuf::from(&document)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| document.clone());

    let text = client
        .call_json(
            "POST",
            &format!("/api/v1/profiles/{profile}/jobs"),
            Some(body),
            &[
                ("content-type", "application/pdf".to_string()),
                ("x-options", options_text),
                ("x-doc-name", name),
            ],
        )
        .await
        .map_err(|e| format!("the job cannot be sent: {e}"))?;
    let answer: JobAccepted =
        serde_json::from_str(&text).map_err(|e| format!("the answer is not right: {e}"))?;
    println!(
        "the job {} is accepted and it is number {} in the line",
        answer.job_id, answer.position
    );
    Ok(())
}

/// The state of a job.
async fn job(args: &[String]) -> Result<(), String> {
    let path = config_path(args);
    let config = config::load(&path)?;
    let client = client_for(&config, args)?;
    let id =
        option(args, "--id").ok_or_else(|| "the number of the job is needed (--id)".to_string())?;
    let text = client
        .call_json("GET", &format!("/api/v1/jobs/{id}"), None, &[])
        .await
        .map_err(|e| format!("the job cannot be read: {e}"))?;
    let answer: JobStatus =
        serde_json::from_str(&text).map_err(|e| format!("the answer is not right: {e}"))?;
    println!("job {}: {}", answer.job_id, answer.state);
    if let Some(reason) = &answer.reason {
        println!("  why: {reason}");
    }
    Ok(())
}

/// Cancel a job.
///
/// A job that is being printed cannot be stopped, because the print has already started: the
/// server says `409` for that. But a job whose print failed against a printer that is not
/// there goes back into the line, and a moment later it is waiting again and can be
/// cancelled. So the client tries again a few times, and only gives up when the job is
/// really being printed.
async fn cancel(args: &[String]) -> Result<(), String> {
    let path = config_path(args);
    let config = config::load(&path)?;
    let client = client_for(&config, args)?;
    let id =
        option(args, "--id").ok_or_else(|| "the number of the job is needed (--id)".to_string())?;

    let mut last = String::new();
    for try_number in 1..=CANCEL_TRIES {
        match client
            .call_json("DELETE", &format!("/api/v1/jobs/{id}"), None, &[])
            .await
        {
            Ok(_) => {
                println!("the job {id} is canceled");
                return Ok(());
            }
            Err(ApiError::Status { status: 409, body }) => {
                last = body;
                if try_number < CANCEL_TRIES {
                    tokio::time::sleep(std::time::Duration::from_millis(CANCEL_WAIT_MS)).await;
                }
            }
            Err(error) => return Err(format!("the job cannot be canceled: {error}")),
        }
    }
    Err(format!("the job cannot be canceled: {last}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_a_port_takes_the_default_one() {
        assert_eq!(
            split_address("192.168.1.10", 47631),
            ("192.168.1.10".to_string(), 47631)
        );
    }

    #[test]
    fn an_address_with_a_port_takes_that_one() {
        assert_eq!(
            split_address("192.168.1.10:1234", 47631),
            ("192.168.1.10".to_string(), 1234)
        );
    }

    #[test]
    fn an_address_with_a_port_that_is_not_a_number_keeps_the_whole_text() {
        assert_eq!(
            split_address("host:port", 47631),
            ("host:port".to_string(), 47631)
        );
    }

    #[test]
    fn an_option_is_taken_out_of_the_command_line() {
        let args = vec![
            "--server".to_string(),
            "kasir".to_string(),
            "--id".to_string(),
            "12".to_string(),
        ];
        assert_eq!(option(&args, "--server").as_deref(), Some("kasir"));
        assert_eq!(option(&args, "--id").as_deref(), Some("12"));
        assert_eq!(option(&args, "--nope"), None);
    }
}
