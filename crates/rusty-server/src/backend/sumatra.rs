//! The print backend that prints through SumatraPDF.
//!
//! SumatraPDF is a separate program, so it is started as a child process. It is not part of
//! this project and it is not linked into it: it is only called (BLUEPRINT §4).
//!
//! The command is:
//!
//! ```text
//! SumatraPDF.exe -print-to "<printer>" -print-settings "<settings>" -silent <document>
//! ```
//!
//! The tokens of `-print-settings` are the ones of the SumatraPDF documentation:
//!
//! | Option | Token |
//! |---|---|
//! | copies | `3x` |
//! | duplex, long edge | `duplexlong` |
//! | duplex, short edge | `duplexshort` |
//! | one side | `simplex` |
//! | colour | `color` |
//! | grey | `monochrome` |
//! | paper | `paper=A4` and `paperkind=9` |
//! | orientation | `portrait` / `landscape` |
//! | fit on the paper | `fit` |
//!
//! Two things about these tokens were checked against the source of SumatraPDF 3.6.1 and not
//! only against its documentation:
//!
//! - The paper is named twice. SumatraPDF matches the name of the paper against the names
//!   that the driver of the printer uses, and only a name that is exactly the name of the
//!   driver is taken. A driver can call the A4 "A4 210 x 297 mm", and then `paper=A4` is
//!   ignored and the paper of the printer wins. The number of the paper in the `DMPAPER_*`
//!   list of Windows is the same on every machine, so `paperkind=9` goes as well.
//! - The list is read from left to right and the last one wins, so the number of the paper
//!   goes after the name of the paper.
//!
//! The token `ignore-pdf-print-settings` is not sent. It is a token of SumatraPDF 3.7, and
//! the program that is used here is 3.6.1, which does not know it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rusty_proto::options::{PrintMedia, PrintOptions};

use super::{supervise, PrintBackend, PrintError, PrintResult, PrinterInfo};

/// How long a print may take before the process is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

/// The name of the program, when it is on the path.
pub const SUMATRA_NAME: &str = "SumatraPDF.exe";

/// Turn the options into the list of tokens of `-print-settings`.
///
/// The list is a comma-separated list, so the order does not matter, but it is kept in a fixed
/// order so a test can compare it and so a log is readable.
pub fn build_settings(options: &PrintOptions) -> String {
    let mut tokens: Vec<String> = Vec::new();

    // The number of copies is a token of its own: "3x" means three copies. It is not "copies=3".
    if options.copies > 1 {
        tokens.push(format!("{}x", options.copies));
    }

    tokens.push(options.sides.as_sumatra().to_string());
    tokens.push(options.color.as_sumatra().to_string());

    // The paper is named twice, and the number is the one that counts.
    //
    // SumatraPDF matches the name of the paper against the names that the driver of the
    // printer uses, and only a name that is exactly the name of the driver is taken. A driver
    // can call the A4 "A4 210 x 297 mm", and then "paper=A4" is ignored and the paper of the
    // printer wins. The number of the paper in the DMPAPER_* list of Windows is the same
    // everywhere, so "paperkind=9" is sent as well, and it is sent after the name because
    // SumatraPDF reads the list from left to right and the last one wins.
    match options.media {
        PrintMedia::Auto => {
            tokens.push("paper=auto".to_string());
        }
        media => {
            tokens.push(format!("paper={}", media.as_sumatra()));
            if let Some(kind) = media.paper_kind() {
                tokens.push(format!("paperkind={kind}"));
            }
        }
    }

    tokens.push(options.orientation.as_sumatra().to_string());
    match options.pages {
        rusty_proto::options::PrintPages::All => {}
        rusty_proto::options::PrintPages::Odd => tokens.push("odd".to_string()),
        rusty_proto::options::PrintPages::Even => tokens.push("even".to_string()),
    }

    // The document is scaled onto the paper, so it is never cropped. Without this the paper of
    // the printer would win by cropping the page.
    tokens.push("fit".to_string());

    tokens.join(",")
}

/// The backend that prints through SumatraPDF.
pub struct SumatraBackend {
    /// The program. It is a path, so the server can put its own copy next to it.
    program: PathBuf,
    /// How long a print may take.
    timeout: Duration,
    /// The printers of the machine. SumatraPDF has its own list, but the list of Windows is
    /// the one that has the state of the printer, so that is the one that is used.
    printers: Box<dyn PrinterLister>,
}

/// The list of the printers of the machine.
///
/// It is shared by the workers, so it has to be safe to use from more than one thread.
pub trait PrinterLister: Send + Sync {
    /// The printers of the machine.
    fn list(&self) -> Result<Vec<PrinterInfo>, PrintError>;
}

impl SumatraBackend {
    /// A backend that uses the SumatraPDF of the path given.
    pub fn new(program: impl Into<PathBuf>, printers: Box<dyn PrinterLister>) -> Self {
        SumatraBackend {
            program: program.into(),
            timeout: DEFAULT_TIMEOUT,
            printers,
        }
    }

    /// A backend that uses SumatraPDF from the path of the environment, or the one that is
    /// next to the program itself.
    ///
    /// The one next to the program comes first, because a program that is installed in a
    /// folder is meant to find its helper there. The name in the path of the system is the
    /// last try, because it depends on how the program was started.
    pub fn with_default_path(printers: Box<dyn PrinterLister>) -> Self {
        let program = std::env::var_os("RUSTY_SUMATRA")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::current_exe().ok().and_then(|exe| {
                    let folder = exe.parent()?;
                    let candidate = folder.join(SUMATRA_NAME);
                    candidate.exists().then_some(candidate)
                })
            })
            .unwrap_or_else(|| PathBuf::from(SUMATRA_NAME));
        SumatraBackend::new(program, printers)
    }

    /// Set the time a print may take.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The program this backend calls.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The command that would be run for the given print.
    ///
    /// It is built here and not inside the run, so a test can look at it.
    pub fn command(&self, printer: &str, document: &Path, options: &PrintOptions) -> Command {
        let mut command = Command::new(&self.program);
        command
            .arg("-print-to")
            .arg(printer)
            .arg("-print-settings")
            .arg(build_settings(options))
            .arg("-silent")
            .arg(document);
        command
    }
}

impl PrintBackend for SumatraBackend {
    fn list_printers(&self) -> Result<Vec<PrinterInfo>, PrintError> {
        self.printers.list()
    }

    fn print(
        &self,
        printer: &str,
        document: &Path,
        options: &PrintOptions,
    ) -> Result<PrintResult, PrintError> {
        if !document.exists() {
            return Err(PrintError::MissingDocument(document.display().to_string()));
        }

        // The printer has to be on the machine, and the request is corrected against it. This
        // is asked before the program is looked for, because a printer that is not there is a
        // mistake of the caller, while a missing program is a mistake of the installation.
        let printers = self.printers.list()?;
        let info = printers
            .iter()
            .find(|p| p.name == printer)
            .ok_or_else(|| PrintError::UnknownPrinter(printer.to_string()))?;
        let (applied, notes) = supervise(info, options, false);

        // SumatraPDF gives up on a printer when the print system does not give the same count
        // for the papers, the names of the papers and the sizes of the papers. It does not
        // say anything when it does, and nothing is printed. So the job is refused here,
        // with the reason, instead of being lost.
        if !info.counts_agree {
            return Err(PrintError::Failed(format!(
                "the print system does not give the same count for the papers, the names of \
                 the papers and the sizes of the papers, and SumatraPDF would print nothing \
                 for '{}'",
                info.name
            )));
        }

        if !self.program.exists() {
            return Err(PrintError::NotAvailable(format!(
                "{} is not at {}",
                SUMATRA_NAME,
                self.program.display()
            )));
        }

        let mut child = self
            .command(printer, document, &applied)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                PrintError::NotAvailable(format!(
                    "{} could not be started: {e}",
                    self.program.display()
                ))
            })?;

        // SumatraPDF has no output on success, so the wait is done with a deadline. The child
        // is killed when the deadline passes, so a print that hangs does not hang the worker.
        let deadline = Instant::now() + self.timeout;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut detail = format!("SumatraPDF finished with {status}");
                    if notes.is_empty() {
                        detail.push_str(", nothing was changed");
                    } else {
                        detail.push_str(", changed: ");
                        detail.push_str(&notes.join("; "));
                    }
                    if status.success() {
                        return Ok(PrintResult { applied, detail });
                    }
                    return Err(PrintError::Failed(detail));
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        return Err(PrintError::Timeout(self.timeout));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(PrintError::Failed(format!("the wait failed: {e}"))),
            }
        }
    }

    fn supervise(
        &self,
        printer: &PrinterInfo,
        options: &PrintOptions,
    ) -> (PrintOptions, Vec<String>) {
        supervise(printer, options, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_proto::options::{PrintColor, PrintMedia, PrintOrientation, PrintSides};

    fn options() -> PrintOptions {
        PrintOptions::default()
    }

    /// A list of printers that is given, and not asked for.
    struct FixedPrinters(Vec<PrinterInfo>);

    impl PrinterLister for FixedPrinters {
        fn list(&self) -> Result<Vec<PrinterInfo>, PrintError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn a_printer_that_sumatra_pdf_would_refuse_is_refused_here_too() {
        // SumatraPDF gives up on a printer when the print system does not give the same count
        // for the papers, the names and the sizes. It says nothing when it does, and the job
        // is lost. So the job is refused here, with the reason.
        let dir = std::env::temp_dir().join(format!("rusty-sumatra-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let document = dir.join("doc.pdf");
        std::fs::write(&document, b"%PDF-1.7\n").unwrap();

        let printer = PrinterInfo {
            name: "Bad Printer".to_string(),
            driver: "d".to_string(),
            port: "p".to_string(),
            online: true,
            paper_sizes: vec![],
            duplex_supported: false,
            abilities_error: None,
            counts_agree: false,
        };
        let backend = SumatraBackend::new(
            dir.join("SumatraPDF.exe"),
            Box::new(FixedPrinters(vec![printer])),
        );
        let options = PrintOptions::default();
        let error = backend
            .print("Bad Printer", &document, &options)
            .expect_err("the printer is refused");
        let text = error.to_string();
        assert!(
            text.contains("same count"),
            "the reason is in the message: {text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_plain_options_are_one_copy_simplex_colour_a4_portrait() {
        assert_eq!(
            build_settings(&options()),
            "simplex,color,paper=A4,paperkind=9,portrait,fit"
        );
    }

    #[test]
    fn the_number_of_copies_is_a_token_of_its_own() {
        let options = PrintOptions {
            copies: 3,
            ..options()
        };
        assert_eq!(
            build_settings(&options),
            "3x,simplex,color,paper=A4,paperkind=9,portrait,fit"
        );
    }

    #[test]
    fn one_copy_is_left_out_because_it_is_the_default() {
        let options = PrintOptions {
            copies: 1,
            ..options()
        };
        let settings = build_settings(&options);
        assert!(!settings.contains("1x"), "the settings were {settings}");
    }

    #[test]
    fn the_duplex_tokens_are_the_ones_of_the_documentation() {
        let long = PrintOptions {
            sides: PrintSides::DuplexLong,
            ..options()
        };
        assert!(build_settings(&long).contains("duplexlong"));

        let short = PrintOptions {
            sides: PrintSides::DuplexShort,
            ..options()
        };
        assert!(build_settings(&short).contains("duplexshort"));
    }

    #[test]
    fn the_grey_and_the_colour_are_tokens_of_their_own() {
        let grey = PrintOptions {
            color: PrintColor::Monochrome,
            ..options()
        };
        assert!(build_settings(&grey).contains("monochrome"));
        assert!(!build_settings(&grey).contains("color"));
    }

    #[test]
    fn the_paper_is_a_token_with_a_value() {
        let letter = PrintOptions {
            media: PrintMedia::Letter,
            ..options()
        };
        assert!(build_settings(&letter).contains("paper=letter"));
    }

    #[test]
    fn the_paper_also_goes_as_the_number_of_windows() {
        // SumatraPDF only takes a name of a paper when it is exactly the name that the
        // driver of the printer uses, and a driver can call the A4 "A4 210 x 297 mm". The
        // number is the same everywhere, so it goes as well.
        let letter = PrintOptions {
            media: PrintMedia::Letter,
            ..options()
        };
        assert!(build_settings(&letter).contains("paperkind=1"));

        let a4 = build_settings(&options());
        assert!(a4.contains("paperkind=9"), "the settings were {a4}");
    }

    #[test]
    fn the_number_of_the_paper_comes_after_the_name_of_the_paper() {
        // SumatraPDF reads the list from left to right and the last one wins, so the number
        // has to be the last of the two.
        let settings = build_settings(&options());
        let name = settings.find("paper=A4").expect("the name is there");
        let kind = settings.find("paperkind=9").expect("the number is there");
        assert!(name < kind, "the settings were {settings}");
    }

    #[test]
    fn the_paper_of_the_pages_has_no_number() {
        let auto = PrintOptions {
            media: PrintMedia::Auto,
            ..options()
        };
        let settings = build_settings(&auto);
        assert!(
            settings.contains("paper=auto"),
            "the settings were {settings}"
        );
        assert!(
            !settings.contains("paperkind="),
            "the settings were {settings}"
        );
    }

    #[test]
    fn the_orientation_is_a_token_of_its_own() {
        let landscape = PrintOptions {
            orientation: PrintOrientation::Landscape,
            ..options()
        };
        assert!(build_settings(&landscape).contains("landscape"));
    }

    #[test]
    fn the_document_is_scaled_onto_the_paper_so_it_is_never_cropped() {
        assert!(build_settings(&options()).contains("fit"));
    }

    #[test]
    fn odd_and_even_page_selection_are_sent_to_sumatra() {
        let odd = PrintOptions {
            pages: rusty_proto::options::PrintPages::Odd,
            ..options()
        };
        assert!(build_settings(&odd).contains("odd"));

        let even = PrintOptions {
            pages: rusty_proto::options::PrintPages::Even,
            ..options()
        };
        assert!(build_settings(&even).contains("even"));
    }

    #[test]
    fn the_command_has_the_arguments_in_the_order_of_the_documentation() {
        let backend = SumatraBackend::new("SumatraPDF.exe", Box::new(EmptyLister));
        let command = backend.command(
            "Office Printer",
            Path::new("doc.pdf"),
            &PrintOptions {
                copies: 2,
                ..options()
            },
        );
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert_eq!(
            args,
            vec![
                "-print-to",
                "Office Printer",
                "-print-settings",
                "2x,simplex,color,paper=A4,paperkind=9,portrait,fit",
                "-silent",
                "doc.pdf",
            ]
        );
    }

    #[test]
    fn a_document_that_is_not_there_is_refused_before_anything_is_started() {
        let backend = SumatraBackend::new("SumatraPDF.exe", Box::new(EmptyLister));
        let error = backend
            .print("p", Path::new("no-such-file.pdf"), &options())
            .expect_err("the print has to fail");
        assert!(
            matches!(error, PrintError::MissingDocument(_)),
            "it was {error:?}"
        );
    }

    #[test]
    fn a_printer_that_is_not_on_the_machine_is_refused() {
        let backend = SumatraBackend::new("SumatraPDF.exe", Box::new(EmptyLister));
        let path = std::env::temp_dir().join("rusty-sumatra-test.pdf");
        std::fs::write(&path, b"%PDF-1.4").expect("the test file is written");
        let error = backend
            .print("no such printer", &path, &options())
            .expect_err("the print has to fail");
        assert!(
            matches!(error, PrintError::UnknownPrinter(_)),
            "it was {error:?}"
        );
        let _ = std::fs::remove_file(&path);
    }

    struct EmptyLister;

    impl PrinterLister for EmptyLister {
        fn list(&self) -> Result<Vec<PrinterInfo>, PrintError> {
            Ok(Vec::new())
        }
    }
}
