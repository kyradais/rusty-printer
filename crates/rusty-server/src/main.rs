//! The server binary.
//!
//! ```text
//! rusty-server serve
//! rusty-server profile add --name "Kasir" --printer "EPSON L3210 Series"
//! rusty-server profile list
//! rusty-server profile remove <id>
//! rusty-server pin set 123456
//! rusty-server pin clear
//! rusty-server client list
//! rusty-server client revoke <id>
//! ```
//!
//! The command line is here so that the server can be run without the tray and without the
//! admin page. The tray and the page come later and use the same code underneath.

use std::process::ExitCode;

use rusty_proto::options::PrintOptions;

use rusty_server::api;
use rusty_server::auth;
use rusty_server::config::{self, Config};
use rusty_server::db::{self, Profile};
use rusty_server::server;
use rusty_server::tray;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // The reason is written in the log as well, when the log is open. A person who
            // opens the exe with the mouse does not see the console, and the log is where
            // the reason is.
            if rusty_proto::runlog::path().is_some() {
                rusty_proto::runlog::fault(&message);
            } else {
                eprintln!("error: {message}");
            }
            ExitCode::FAILURE
        }
    }
}

/// The text of the help.
const HELP: &str = "\
rusty-server — the server of rusty-printer

usage:
  rusty-server                (the same as `serve`: the server starts and the dashboard opens)
  rusty-server serve
  rusty-server profile add --name <name> --printer <windows printer> [--id <id>]
  rusty-server profile list
  rusty-server profile remove <id>
  rusty-server pin set <pin>
  rusty-server pin clear
  rusty-server client list
  rusty-server client revoke <id>
  rusty-server info
  rusty-server tray
  rusty-server service install [--data-dir <folder>]
  rusty-server service uninstall | start | stop | status | run

the options:
  --data-dir <folder>   the folder of the server. It is %ProgramData%\\rusty-printer
                        on Windows, and ~/.local/share/rusty-printer everywhere else.
  --port <port>         the port of the API. It is 47631 when it is not given.
";

/// Run the command line.
fn run(args: &[String]) -> Result<(), String> {
    // The exe is opened with the mouse most of the time, and then there is no word at all.
    // The server runs then, and not a text of help that closes right away.
    let Some(command) = args.first() else {
        return serve(&[]);
    };

    let rest = &args[1..];
    match command.as_str() {
        "serve" => serve(rest),
        "tray" => run_tray(rest),
        "service" => service_command(rest),
        "profile" => profile(rest),
        "pin" => pin(rest),
        "client" => client(rest),
        "info" => info(rest),
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("'{other}' is not a command of the server")),
    }
}

/// The configuration of the server, with the folder that was given on the command line.
fn config_of(args: &[String]) -> Result<Config, String> {
    let mut config = Config::default();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--data-dir" {
            index += 1;
            let folder = args
                .get(index)
                .ok_or_else(|| "--data-dir wants a folder".to_string())?;
            config.data_dir = std::path::PathBuf::from(folder);
        }
        if args[index] == "--discovery-port" {
            index += 1;
            let port = args
                .get(index)
                .ok_or_else(|| "--discovery-port wants a number".to_string())?
                .parse::<u16>()
                .map_err(|_| "--discovery-port wants a number".to_string())?;
            config.discovery_port = port;
        }
        if args[index] == "--port" {
            index += 1;
            let port = args
                .get(index)
                .ok_or_else(|| "--port wants a number".to_string())?
                .parse::<u16>()
                .map_err(|_| "--port wants a number".to_string())?;
            config.listen.set_port(port);
        }
        index += 1;
    }
    config::load(&mut config)?;
    Ok(config)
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
///
/// The caller gives the arguments without the subcommand, so the value is the first one.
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

/// Start the server and listen.
fn serve(args: &[String]) -> Result<(), String> {
    serve_mode(args, true)
}

/// Run the Server Service without creating any user-session UI.
fn service_run(args: &[String]) -> Result<(), String> {
    serve_mode(args, false)
}

fn service_command(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("run") => service_run(&args[1..]),
        Some("install") => {
            let executable = std::env::current_exe()
                .map_err(|error| format!("the path of this program cannot be read: {error}"))?;
            let data_dir = match args {
                [_, flag, path] if flag == "--data-dir" && !path.trim().is_empty() => {
                    std::path::PathBuf::from(path)
                }
                [_] => config::service_data_dir(),
                _ => {
                    return Err(
                        "usage: rusty-server service install [--data-dir <folder>]".to_string(),
                    );
                }
            };
            rusty_server::windows_service::install(&executable.to_string_lossy(), &data_dir)
        }
        Some("uninstall") => rusty_server::windows_service::uninstall(),
        Some("start") => rusty_server::windows_service::start(),
        Some("stop") => rusty_server::windows_service::stop(),
        Some("status") => {
            let state = rusty_server::windows_service::status()?;
            println!(
                "the service '{}' is {state}",
                rusty_server::windows_service::SERVICE_NAME
            );
            Ok(())
        }
        _ => Err("usage: rusty-server service install [--data-dir <folder>] | uninstall | start | stop | status | run".to_string()),
    }
}

/// Start the separate tray process for an already-running Windows Service.
fn run_tray(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("the tray command takes no options".to_string());
    }
    #[cfg(windows)]
    {
        let state = rusty_server::windows_service::status()?;
        if state != rusty_server::windows_service::State::Running {
            return Err(format!(
                "the server service is {}. Install and start it before opening the tray.",
                state.as_str()
            ));
        }
        let dashboard = format!("http://127.0.0.1:{}/", rusty_server::admin_api::ADMIN_PORT);
        let _tray = tray::spawn_separate(&dashboard)?;
        tray::open_in_browser(&dashboard);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    }
    #[cfg(not(windows))]
    {
        Err("the server tray is only supported on Windows".to_string())
    }
}

fn serve_mode(args: &[String], desktop: bool) -> Result<(), String> {
    let config = config_of(args)?;

    // The log is opened before anything else, so every fault from now on is written down in
    // a file that a person can read. A person who opens the exe with the mouse sees a
    // window of a console that closes right away, and this file is where the reason of a
    // fault is.
    let log_path = rusty_proto::runlog::path_in(&config.data_dir);
    rusty_proto::runlog::open(log_path.clone());
    rusty_proto::runlog::line(&format!(
        "the server starts. the data folder is {}",
        config.data_dir.display()
    ));

    let under_service_manager = if desktop {
        false
    } else {
        rusty_server::windows_service::run_as_service()?
    };

    let result =
        (|| {
            let runtime = tokio::runtime::Runtime::new()
                .map_err(|e| format!("the runtime of the server cannot be made: {e}"))?;
            runtime.block_on(async move {
        let server = server::build(&config)?;
        println!("the server listens on {}", server.address);
        println!("the certificate: {}", server.tls.fingerprint_plain());
        println!("the data folder: {}", config.data_dir.display());

        // The program that does the printing is said, so a person knows where it is, and
        // it is said when it is not there, so a person knows what to do about it.
        #[cfg(windows)]
        {
            let program = rusty_server::backend::sumatra::SumatraBackend::with_default_path(
                Box::new(rusty_server::backend::powershell::PowerShellPrinterLister),
            );
            let path = program.program().display().to_string();
            if program.program().exists() {
                println!("the program that prints: {path}");
            } else {
                eprintln!(
                    "warning: the program that prints is not there: {path}\n\
                     the server works, but every print says that it is missing. Put \
                     SumatraPDF.exe next to rusty-server.exe, or point RUSTY_SUMATRA at it."
                );
            }
        }

        // The discovery of the servers is in a thread of its own, because it is UDP and it
        // does not stop the server when it fails.
        rusty_server::discovery::spawn(
            config.discovery_port,
            server.state.server_id.clone(),
            server.state.name.clone(),
            config.listen.port(),
        );

        server::start_workers(&server);

        // The dashboard and the API of the admin come up on the loopback of this machine.
        //
        // The admin server is a server of its own, on a port of its own, and it is bound to
        // 127.0.0.1 and to nothing else. The dashboard is in the binary, so there is nothing
        // to install and nothing to lose.
        let admin = server.clone();
        match server::listen_admin(admin).await {
            Ok(admin_address) => {
                let dashboard = format!("http://{admin_address}/");
                println!("the dashboard is on {dashboard}");

                if desktop {
                    match tray::spawn(server.state.clone(), &dashboard) {
                        Ok(_) => {}
                        Err(error) => {
                            eprintln!("rusty-server: the icon of the tray cannot be made: {error}");
                        }
                    }
                    tray::open_in_browser(&dashboard);
                }
            }
            Err(error) => {
                // The server itself is the important thing. If the admin port is taken, the
                // server still runs, and it says so.
                eprintln!(
                    "rusty-server: the dashboard could not be started on the port {}: {error}",
                    rusty_server::admin_api::ADMIN_PORT
                );
            }
        }

        let address = server::listen(server)
            .await
            .map_err(|e| format!("the server cannot listen: {e}"))?;
        if under_service_manager {
            rusty_server::windows_service::mark_running()?;
        }
        println!("the server is listening on {address}");
        if under_service_manager {
            while !rusty_server::windows_service::must_stop() {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        } else {
            tokio::signal::ctrl_c()
                .await
                .map_err(|e| format!("the server cannot stop: {e}"))?;
        }
        Ok(())
        })
        })();
    if under_service_manager {
        if let Err(finish_error) = rusty_server::windows_service::finish() {
            return match result {
                Ok(()) => Err(finish_error),
                Err(error) => Err(format!("{error}; additionally, {finish_error}")),
            };
        }
    }
    result
}

/// The commands of the profiles.
fn profile(args: &[String]) -> Result<(), String> {
    let what = args.first().map(String::as_str).unwrap_or("");
    let config = config_of(args)?;
    let connection = db::open(&config.database_path()).map_err(|e| e.to_string())?;

    match what {
        "add" => {
            let name =
                option(args, "--name").ok_or_else(|| "profile add wants a --name".to_string())?;
            let printer = option(args, "--printer")
                .ok_or_else(|| "profile add wants a --printer".to_string())?;
            let id = option(args, "--id").unwrap_or_else(api::new_id);
            // The PIN of the profile is optional. It is hashed at once, and only the hash is
            // written down.
            let pin_hash = match option(args, "--pin") {
                Some(pin) => Some(auth::hash_pin(&pin).map_err(|e| e.to_string())?),
                None => None,
            };
            let profile = Profile {
                id: id.clone(),
                name,
                windows_printer: printer.clone(),
                enabled: true,
                defaults: PrintOptions::default(),
                created_at: api::now(),
                pin_hash,
            };
            db::insert_profile(&connection, &profile).map_err(|e| e.to_string())?;
            db::audit(
                &connection,
                &api::now(),
                "admin",
                "profile.add",
                &format!("the profile '{id}' for '{printer}'"),
            )
            .map_err(|e| e.to_string())?;
            println!("the profile '{id}' is added for the printer '{printer}'");
            Ok(())
        }
        "list" => {
            let profiles = db::list_profiles(&connection).map_err(|e| e.to_string())?;
            if profiles.is_empty() {
                println!("there is no profile yet");
            }
            for p in profiles {
                println!(
                    "{}\t{}\t{}\t{}",
                    p.id,
                    if p.enabled { "on" } else { "off" },
                    p.name,
                    p.windows_printer
                );
            }
            Ok(())
        }
        "remove" => {
            let id = positional(&args[1..])
                .ok_or_else(|| "profile remove wants the id of the profile".to_string())?;
            db::delete_profile(&connection, &id).map_err(|e| e.to_string())?;
            db::audit(
                &connection,
                &api::now(),
                "admin",
                "profile.remove",
                &format!("the profile '{id}'"),
            )
            .map_err(|e| e.to_string())?;
            println!("the profile '{id}' is removed");
            Ok(())
        }
        other => Err(format!("'profile {other}' is not a command")),
    }
}

/// The commands of the PIN.
fn pin(args: &[String]) -> Result<(), String> {
    let what = args.first().map(String::as_str).unwrap_or("");
    let config = config_of(args)?;
    let connection = db::open(&config.database_path()).map_err(|e| e.to_string())?;

    match what {
        "set" => {
            let value =
                positional(&args[1..]).ok_or_else(|| "pin set wants the PIN".to_string())?;
            if value.len() < 4 || !value.chars().all(|c| c.is_ascii_digit()) {
                return Err("the PIN must be at least four digits".to_string());
            }
            let hash = auth::hash_pin(&value)?;
            db::set_setting(&connection, auth::PIN_SETTING_KEY, &hash)
                .map_err(|e| e.to_string())?;
            db::audit(
                &connection,
                &api::now(),
                "admin",
                "pin.set",
                "the PIN of the server was set",
            )
            .map_err(|e| e.to_string())?;
            println!("the PIN is set");
            Ok(())
        }
        "clear" => {
            db::delete_setting(&connection, auth::PIN_SETTING_KEY).map_err(|e| e.to_string())?;
            db::audit(
                &connection,
                &api::now(),
                "admin",
                "pin.clear",
                "the PIN of the server was cleared",
            )
            .map_err(|e| e.to_string())?;
            println!("the PIN is cleared, so nobody can pair");
            Ok(())
        }
        other => Err(format!("'pin {other}' is not a command")),
    }
}

/// The commands of the clients.
fn client(args: &[String]) -> Result<(), String> {
    let what = args.first().map(String::as_str).unwrap_or("");
    let config = config_of(args)?;
    let connection = db::open(&config.database_path()).map_err(|e| e.to_string())?;

    match what {
        "list" => {
            let clients = db::list_clients(&connection).map_err(|e| e.to_string())?;
            if clients.is_empty() {
                println!("no client has paired yet");
            }
            for c in clients {
                println!(
                    "{}\t{}\t{}\t{}",
                    c.id,
                    if c.revoked { "revoked" } else { "ok" },
                    c.name,
                    c.last_seen.unwrap_or_else(|| "never".to_string())
                );
            }
            Ok(())
        }
        "revoke" => {
            let id = positional(&args[1..])
                .ok_or_else(|| "client revoke wants the id of the client".to_string())?;
            db::revoke_client(&connection, &id).map_err(|e| e.to_string())?;
            db::audit(
                &connection,
                &api::now(),
                "admin",
                "client.revoke",
                &format!("the client '{id}'"),
            )
            .map_err(|e| e.to_string())?;
            println!("the token of the client '{id}' does not work any more");
            Ok(())
        }
        other => Err(format!("'client {other}' is not a command")),
    }
}

/// Say what the server is.
fn info(args: &[String]) -> Result<(), String> {
    let config = config_of(args)?;
    let connection = db::open(&config.database_path()).map_err(|e| e.to_string())?;
    let server_id = db::get_setting(&connection, "server_id")
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| "not made yet".to_string());
    let pin = db::get_setting(&connection, auth::PIN_SETTING_KEY)
        .map_err(|e| e.to_string())?
        .is_some();
    println!("the identity of the server: {server_id}");
    println!("the name of the server: {}", config.name);
    println!("the data folder: {}", config.data_dir.display());
    println!("a client can pair: {}", if pin { "yes" } else { "no" });
    Ok(())
}
