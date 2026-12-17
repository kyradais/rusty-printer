//! The command line of the server: list the printers and print a document.
//!
//! ```text
//! rusty-cli printers --json
//! rusty-cli print --printer "Microsoft Print to PDF" file.pdf --copies 2 --sides duplexlong
//! ```
//!
//! The CLI is here so the print backend can be tried by hand, without the server, the queue and
//! the network. It is the same backend that the server uses, so what works here works there.

use std::path::PathBuf;
use std::process::ExitCode;

use rusty_proto::options::{PrintColor, PrintMedia, PrintOptions, PrintSides};
#[cfg(not(windows))]
use rusty_server::backend::fake::FakePrintBackend;
use rusty_server::backend::powershell::PowerShellPrinterLister;
#[cfg(windows)]
use rusty_server::backend::sumatra::SumatraBackend;
#[cfg(not(windows))]
use rusty_server::backend::sumatra::SUMATRA_NAME;
use rusty_server::backend::{PrintBackend, PrintError};

/// What the command line was asked to do.
#[derive(Debug)]
enum Command {
    /// List the printers of the machine.
    Printers { json: bool },
    /// Print one document.
    Print {
        printer: String,
        document: PathBuf,
        options: PrintOptions,
        orientation: Option<rusty_proto::options::PrintOrientation>,
    },
    /// Print the help.
    Help,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Run the command line and give the text that goes to the standard output.
fn run(args: &[String]) -> Result<(), String> {
    let command = parse(args)?;
    match command {
        Command::Help => {
            print!("{HELP}");
            Ok(())
        }
        Command::Printers { json } => {
            let printers = backend()?.list_printers().map_err(|e| e.to_string())?;
            if json {
                let value = serde_json::json!({
                    "printers": printers
                        .iter()
                        .map(|p| serde_json::json!({
                            "name": p.name,
                            "driver": p.driver,
                            "port": p.port,
                            "online": p.online,
                            "paper_sizes": p.paper_sizes,
                            "duplex_supported": p.duplex_supported,
                            "abilities_error": p.abilities_error,
                            "counts_agree": p.counts_agree,
                        }))
                        .collect::<Vec<_>>(),
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?
                );
            } else {
                if printers.is_empty() {
                    println!("there is no printer on this machine");
                }
                for p in &printers {
                    println!(
                        "{}\t{}\t{}\t{}\t{}",
                        p.name,
                        p.driver,
                        p.port,
                        if p.online { "online" } else { "offline" },
                        if p.duplex_supported {
                            "duplex"
                        } else {
                            "simplex"
                        }
                    );
                }
            }
            Ok(())
        }
        Command::Print {
            printer,
            document,
            options,
            orientation,
        } => {
            let mut options = options;
            if let Some(orientation) = orientation {
                options.orientation = orientation;
            }
            options.validate()?;

            let backend = backend()?;
            let result = backend
                .print(&printer, &document, &options)
                .map_err(|e| e.to_string())?;
            println!("printed");
            println!("printer:  {}", printer);
            println!(
                "options:  {} copies, {}, {}, {}, {}",
                result.applied.copies,
                result.applied.sides.as_sumatra(),
                result.applied.color.as_sumatra(),
                result.applied.media.as_sumatra(),
                result.applied.orientation.as_sumatra(),
            );
            println!("detail:   {}", result.detail);
            Ok(())
        }
    }
}

/// The backend that the CLI uses.
///
/// On Windows it is the real one, through SumatraPDF. Everywhere else it is the fake, so the
/// CLI can be tried on a machine that has no printer and no Windows.
fn backend() -> Result<Box<dyn PrintBackend>, String> {
    #[cfg(windows)]
    {
        Ok(Box::new(SumatraBackend::with_default_path(Box::new(
            PowerShellPrinterLister,
        ))))
    }
    #[cfg(not(windows))]
    {
        let _ = (SUMATRA_NAME, PowerShellPrinterLister);
        let output = std::env::temp_dir().join("rusty-cli-printed");
        Ok(Box::new(FakePrintBackend::new(output)))
    }
}

/// Read the command line.
fn parse(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Ok(Command::Help);
    }

    match args[0].as_str() {
        "help" | "--help" | "-h" => Ok(Command::Help),
        "printers" => {
            let mut json = false;
            for arg in &args[1..] {
                match arg.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("unknown argument '{other}' for 'printers'")),
                }
            }
            Ok(Command::Printers { json })
        }
        "print" => parse_print(&args[1..]),
        other => Err(format!("unknown command '{other}'. Try 'rusty-cli help'.")),
    }
}

/// Read the arguments of the `print` command.
fn parse_print(args: &[String]) -> Result<Command, String> {
    let mut printer: Option<String> = None;
    let mut document: Option<PathBuf> = None;
    let mut options = PrintOptions::default();
    let mut orientation: Option<rusty_proto::options::PrintOrientation> = None;

    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        // A value is read with a helper, so a missing value is an error and not a panic.
        let mut value = |name: &str| -> Result<String, String> {
            index += 1;
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("the argument '{name}' needs a value"))
        };

        match arg {
            "--printer" => printer = Some(value("--printer")?),
            "--copies" => {
                let raw = value("--copies")?;
                let copies: u32 = raw
                    .parse()
                    .map_err(|_| format!("the number of copies '{raw}' is not a number"))?;
                options.copies = copies;
            }
            "--sides" => {
                let raw = value("--sides")?;
                options.sides = match raw.as_str() {
                    "simplex" => PrintSides::Simplex,
                    "duplex" | "duplexlong" => PrintSides::DuplexLong,
                    "duplexshort" => PrintSides::DuplexShort,
                    other => {
                        return Err(format!(
                            "the sides '{other}' are not known. Use simplex, duplex or duplexshort."
                        ))
                    }
                };
            }
            "--color" => {
                let raw = value("--color")?;
                options.color = match raw.as_str() {
                    "color" => PrintColor::Color,
                    "monochrome" => PrintColor::Monochrome,
                    other => {
                        return Err(format!(
                            "the colour '{other}' is not known. Use color or monochrome."
                        ))
                    }
                };
            }
            "--media" => {
                let raw = value("--media")?;
                options.media = match raw.to_lowercase().as_str() {
                    "a2" => PrintMedia::A2,
                    "a3" => PrintMedia::A3,
                    "a4" => PrintMedia::A4,
                    "a5" => PrintMedia::A5,
                    "a6" => PrintMedia::A6,
                    "letter" => PrintMedia::Letter,
                    "legal" => PrintMedia::Legal,
                    "tabloid" => PrintMedia::Tabloid,
                    "statement" => PrintMedia::Statement,
                    "auto" => PrintMedia::Auto,
                    other => return Err(format!("the paper '{other}' is not known.")),
                };
            }
            "--orientation" => {
                let raw = value("--orientation")?;
                orientation = Some(match raw.as_str() {
                    "portrait" => rusty_proto::options::PrintOrientation::Portrait,
                    "landscape" => rusty_proto::options::PrintOrientation::Landscape,
                    other => {
                        return Err(format!(
                            "the orientation '{other}' is not known. Use portrait or landscape."
                        ))
                    }
                });
            }
            other if other.starts_with('-') => {
                return Err(format!("the argument '{other}' is not known"))
            }
            other => {
                if document.is_some() {
                    return Err("only one document can be printed at a time".to_string());
                }
                document = Some(PathBuf::from(other));
            }
        }
        index += 1;
    }

    let printer = printer.ok_or("the printer is missing. Use --printer \"<name>\".")?;
    let document = document.ok_or("the document is missing. Give the path of a PDF.")?;

    Ok(Command::Print {
        printer,
        document,
        options,
        orientation,
    })
}

const HELP: &str = "\
rusty-cli — the print backend of rusty-printer, on the command line

  rusty-cli printers [--json]                 list the printers of this machine
  rusty-cli print --printer <name> <file.pdf> [options]

The options of the print:

  --copies <n>          how many copies, 1 to 99 (default 1)
  --sides <mode>        simplex, duplex (long edge) or duplexshort
  --color <mode>        color or monochrome
  --media <paper>       a2, a3, a4, a5, a6, letter, legal, tabloid, statement, auto
  --orientation <mode>  portrait or landscape

On Windows the document is printed through SumatraPDF. Everywhere else it is copied into a
folder, so the command line can be tried without a printer.
";

/// The error of the backend, as a string. It is used by the tests of the command line.
pub fn describe(error: &PrintError) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_argument_gives_the_help() {
        assert!(matches!(parse(&[]).expect("it parses"), Command::Help));
    }

    #[test]
    fn the_printers_can_be_asked_for_as_json() {
        let command = parse(&args(&["printers", "--json"])).expect("it parses");
        assert!(matches!(command, Command::Printers { json: true }));
    }

    #[test]
    fn an_unknown_command_is_refused() {
        let error = parse(&args(&["nonsense"])).expect_err("it has to be refused");
        assert!(error.contains("unknown command"), "it was {error}");
    }

    #[test]
    fn a_print_needs_a_printer_and_a_document() {
        let error = parse(&args(&["print", "doc.pdf"])).expect_err("it has to be refused");
        assert!(error.contains("printer is missing"), "it was {error}");

        let error = parse(&args(&["print", "--printer", "p"])).expect_err("it has to be refused");
        assert!(error.contains("document is missing"), "it was {error}");
    }

    #[test]
    fn the_print_options_are_read() {
        let command = parse(&args(&[
            "print",
            "--printer",
            "Office Printer",
            "--copies",
            "3",
            "--sides",
            "duplexshort",
            "--color",
            "monochrome",
            "--media",
            "letter",
            "--orientation",
            "landscape",
            "doc.pdf",
        ]))
        .expect("it parses");

        match command {
            Command::Print {
                printer,
                document,
                options,
                orientation,
            } => {
                assert_eq!(printer, "Office Printer");
                assert_eq!(document, PathBuf::from("doc.pdf"));
                assert_eq!(options.copies, 3);
                assert_eq!(options.sides, PrintSides::DuplexShort);
                assert_eq!(options.color, PrintColor::Monochrome);
                assert_eq!(options.media, PrintMedia::Letter);
                assert_eq!(
                    orientation,
                    Some(rusty_proto::options::PrintOrientation::Landscape)
                );
            }
            other => panic!("it was {other:?}"),
        }
    }

    #[test]
    fn a_value_that_is_missing_is_an_error_and_not_a_panic() {
        let error = parse(&args(&["print", "--printer", "p", "--copies"]))
            .expect_err("it has to be refused");
        assert!(error.contains("needs a value"), "it was {error}");
    }

    #[test]
    fn a_number_of_copies_that_is_not_a_number_is_refused() {
        let error = parse(&args(&[
            "print",
            "--printer",
            "p",
            "--copies",
            "many",
            "d.pdf",
        ]))
        .expect_err("it has to be refused");
        assert!(error.contains("not a number"), "it was {error}");
    }

    #[test]
    fn an_option_that_is_not_known_is_refused() {
        let error = parse(&args(&["print", "--printer", "p", "--glitter", "d.pdf"]))
            .expect_err("it has to be refused");
        assert!(error.contains("not known"), "it was {error}");
    }

    #[test]
    fn two_documents_are_refused() {
        let error = parse(&args(&["print", "--printer", "p", "a.pdf", "b.pdf"]))
            .expect_err("it has to be refused");
        assert!(error.contains("only one document"), "it was {error}");
    }

    #[test]
    fn a_paper_that_is_not_known_is_refused() {
        let error = parse(&args(&[
            "print",
            "--printer",
            "p",
            "--media",
            "b7",
            "d.pdf",
        ]))
        .expect_err("it has to be refused");
        assert!(error.contains("not known"), "it was {error}");
    }

    #[test]
    fn the_duplex_of_the_cli_is_the_long_edge() {
        let command = parse(&args(&[
            "print",
            "--printer",
            "p",
            "--sides",
            "duplex",
            "d.pdf",
        ]))
        .expect("it parses");
        match command {
            Command::Print { options, .. } => assert_eq!(options.sides, PrintSides::DuplexLong),
            other => panic!("it was {other:?}"),
        }
    }
}
