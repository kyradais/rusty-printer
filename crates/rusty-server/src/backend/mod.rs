//! The print backend of the server.

pub mod fake;
pub mod powershell;
pub mod sumatra;

use std::fmt;
use std::path::Path;
use std::time::Duration;

use rusty_proto::options::PrintOptions;

/// What the server knows about one printer of the machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrinterInfo {
    /// The name of the printer, as Windows reports it. This is what `-print-to` gets.
    pub name: String,
    /// The driver of the printer.
    pub driver: String,
    /// The port of the printer.
    pub port: String,
    /// Whether the printer is ready to take a job.
    pub online: bool,
    /// The paper sizes the printer supports.
    pub paper_sizes: Vec<String>,
    /// Whether the printer can print on both sides.
    pub duplex_supported: bool,
    /// Why the papers and the duplex are not known, when they are not known.
    ///
    /// An empty list of papers means that nobody answered the question. Without the reason
    /// there is only a guess about why, and a guess is not worth writing down.
    pub abilities_error: Option<String>,
    /// Whether the print system gives the same count for the papers, the names of the papers
    /// and the sizes of the papers.
    ///
    /// SumatraPDF gives up on a printer when the three counts are not the same, and then
    /// nothing is printed at all. So a printer that does not pass this cannot be printed on,
    /// and the server has to say so instead of taking the job and losing it.
    pub counts_agree: bool,
}

impl PrinterInfo {
    /// Whether the printer can take the paper of the given media.
    ///
    /// The names of the paper of a printer are the names of the driver, and they do not always
    /// match the names of SumatraPDF. So the comparison is loose: only the size that matches
    /// exactly is taken, and anything unknown is taken as supported, because refusing a paper
    /// that the printer does have would be worse than trying it.
    pub fn supports_media(&self, media: rusty_proto::options::PrintMedia) -> bool {
        if self.paper_sizes.is_empty() {
            return true;
        }
        let wanted = media.as_sumatra();
        let wanted_lower = wanted.to_lowercase();
        self.paper_sizes.iter().any(|size| {
            let size = size.trim();
            size.eq_ignore_ascii_case(wanted)
                || size.eq_ignore_ascii_case(&wanted_lower)
                // "A4" and "A4 210 x 297 mm" are the same paper.
                || size.to_lowercase().starts_with(&format!("{wanted_lower} "))
                // Some drivers write it the other way round: "210 x 297 mm A4".
                || size.to_lowercase().ends_with(&format!(" {wanted_lower}"))
        })
    }
}

/// Why a print did not work.
#[derive(Debug)]
pub enum PrintError {
    /// The printer is not on the machine.
    UnknownPrinter(String),
    /// The file to print is not there.
    MissingDocument(String),
    /// The backend could not be started.
    NotAvailable(String),
    /// The print itself failed.
    Failed(String),
    /// The print took longer than the time that was given to it.
    Timeout(Duration),
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintError::UnknownPrinter(name) => {
                write!(f, "the printer '{name}' is not on this machine")
            }
            PrintError::MissingDocument(path) => write!(f, "the document '{path}' is not there"),
            PrintError::NotAvailable(what) => {
                write!(f, "the print backend is not available: {what}")
            }
            PrintError::Failed(what) => write!(f, "the print failed: {what}"),
            PrintError::Timeout(d) => write!(f, "the print took longer than {d:?}"),
        }
    }
}

impl std::error::Error for PrintError {}

/// The result of a print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintResult {
    /// The options that were really used, after the backend corrected the request.
    pub applied: PrintOptions,
    /// What the backend did, for the log and for the admin UI.
    pub detail: String,
}

/// The way the server prints.
///
/// Every implementation has to be safe to call with options that come from the network, so the
/// values are enums and never free text.
///
/// The backend is shared by the workers, and the workers run in the blocking pool of tokio,
/// so the backend has to be safe to use from more than one thread at a time.
pub trait PrintBackend: Send + Sync {
    /// The printers of this machine.
    fn list_printers(&self) -> Result<Vec<PrinterInfo>, PrintError>;

    /// Print one document.
    ///
    /// The backend is the **supervisor** (BLUEPRINT §5.4): it knows what the printer can really
    /// do, so it corrects the request and reports what it really used. The paper of the printer
    /// wins over the paper that was asked for, the duplex support of the printer wins over the
    /// duplex that was asked for, and the copies are always honoured.
    fn print(
        &self,
        printer: &str,
        document: &Path,
        options: &PrintOptions,
    ) -> Result<PrintResult, PrintError>;

    /// Correct the request against what the printer can do.
    ///
    /// This is the part of the supervisor that does not need a printer, so it is a function and
    /// it is tested on Linux.
    fn supervise(
        &self,
        printer: &PrinterInfo,
        options: &PrintOptions,
    ) -> (PrintOptions, Vec<String>);
}

/// Correct the request against what the printer can do, and say what was changed.
///
/// The rules of BLUEPRINT §5.4:
///
/// - the paper of the printer wins over the paper that was asked for, so the document is scaled
///   onto the paper and never cropped;
/// - the duplex support of the printer wins over the duplex that was asked for;
/// - the colour is only forced when the profile says so, which the caller has already decided,
///   so it is left alone here;
/// - the copies are always honoured.
///
/// Every change is returned, so it can be shown to the user and stored with the job.
pub fn supervise(
    printer: &PrinterInfo,
    options: &PrintOptions,
    force_monochrome: bool,
) -> (PrintOptions, Vec<String>) {
    let mut applied = *options;
    let mut notes = Vec::new();

    if !printer.supports_media(applied.media) {
        // The paper of the printer wins. The paper it supports is taken from the list of the
        // driver, and when nothing matches the paper of the request is left alone, because the
        // driver may still take it even though it does not report it.
        if let Some(fallback) = printer.paper_sizes.first() {
            let wanted = applied.media.as_sumatra();
            if !fallback.to_lowercase().starts_with(&wanted.to_lowercase()) {
                notes.push(format!(
                    "the printer does not have {wanted}, so the paper of the printer is used instead"
                ));
                if let Some(media) = media_from_name(fallback) {
                    applied.media = media;
                }
            }
        }
    }

    if applied.sides.is_duplex() && !printer.duplex_supported {
        applied.sides = rusty_proto::options::PrintSides::Simplex;
        notes.push(
            "the printer cannot print on both sides, so it is printed on one side".to_string(),
        );
    }

    if force_monochrome && applied.color == rusty_proto::options::PrintColor::Color {
        applied.color = rusty_proto::options::PrintColor::Monochrome;
        notes.push("the profile says grey, so the colour is turned off".to_string());
    }

    (applied, notes)
}

/// Read the name of a paper and give the media back, when the name is one that is known.
///
/// The names of the drivers are many, so only the common ones are taken. Anything else gives
/// `None`, and the caller keeps what it had.
pub fn media_from_name(name: &str) -> Option<rusty_proto::options::PrintMedia> {
    use rusty_proto::options::PrintMedia;
    let lower = name.trim().to_lowercase();
    if lower.starts_with("a4") {
        Some(PrintMedia::A4)
    } else if lower.starts_with("a3") {
        Some(PrintMedia::A3)
    } else if lower.starts_with("a5") {
        Some(PrintMedia::A5)
    } else if lower.starts_with("a6") {
        Some(PrintMedia::A6)
    } else if lower.starts_with("a2") {
        Some(PrintMedia::A2)
    } else if lower.starts_with("letter") {
        Some(PrintMedia::Letter)
    } else if lower.starts_with("legal") {
        Some(PrintMedia::Legal)
    } else if lower.starts_with("tabloid") {
        Some(PrintMedia::Tabloid)
    } else if lower.starts_with("statement") {
        Some(PrintMedia::Statement)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_proto::options::{PrintColor, PrintMedia, PrintSides};

    fn printer_with_paper(paper: &[&str], duplex: bool) -> PrinterInfo {
        PrinterInfo {
            name: "test".to_string(),
            driver: "test".to_string(),
            port: "test".to_string(),
            online: true,
            paper_sizes: paper.iter().map(|s| s.to_string()).collect(),
            duplex_supported: duplex,
            abilities_error: None,
            counts_agree: true,
        }
    }

    #[test]
    fn a_printer_that_has_the_paper_keeps_it() {
        let printer = printer_with_paper(&["A4"], false);
        let options = PrintOptions {
            media: PrintMedia::A4,
            ..PrintOptions::default()
        };
        let (applied, notes) = supervise(&printer, &options, false);
        assert_eq!(applied.media, PrintMedia::A4);
        assert!(notes.is_empty(), "there was a note: {notes:?}");
    }

    #[test]
    fn the_paper_of_the_printer_wins_when_it_does_not_have_the_one_that_was_asked_for() {
        let printer = printer_with_paper(&["Letter"], false);
        let options = PrintOptions {
            media: PrintMedia::A4,
            ..PrintOptions::default()
        };
        let (applied, notes) = supervise(&printer, &options, false);
        assert_eq!(applied.media, PrintMedia::Letter);
        assert_eq!(notes.len(), 1, "there was a note: {notes:?}");
    }

    #[test]
    fn a_printer_without_a_duplex_prints_on_one_side() {
        let printer = printer_with_paper(&["A4"], false);
        let options = PrintOptions {
            sides: PrintSides::DuplexLong,
            ..PrintOptions::default()
        };
        let (applied, notes) = supervise(&printer, &options, false);
        assert_eq!(applied.sides, PrintSides::Simplex);
        assert_eq!(notes.len(), 1, "there was a note: {notes:?}");
    }

    #[test]
    fn a_printer_with_a_duplex_keeps_the_duplex_that_was_asked_for() {
        let printer = printer_with_paper(&["A4"], true);
        let options = PrintOptions {
            sides: PrintSides::DuplexShort,
            ..PrintOptions::default()
        };
        let (applied, notes) = supervise(&printer, &options, false);
        assert_eq!(applied.sides, PrintSides::DuplexShort);
        assert!(notes.is_empty(), "there was a note: {notes:?}");
    }

    #[test]
    fn the_copies_are_always_honoured() {
        let printer = printer_with_paper(&["A4"], false);
        let options = PrintOptions {
            copies: 7,
            ..PrintOptions::default()
        };
        let (applied, _) = supervise(&printer, &options, false);
        assert_eq!(applied.copies, 7);
    }

    #[test]
    fn the_colour_is_only_turned_off_when_the_profile_says_so() {
        let printer = printer_with_paper(&["A4"], false);
        let options = PrintOptions {
            color: PrintColor::Color,
            ..PrintOptions::default()
        };
        let (applied, notes) = supervise(&printer, &options, false);
        assert_eq!(applied.color, PrintColor::Color);
        assert!(notes.is_empty(), "there was a note: {notes:?}");

        let (applied, notes) = supervise(&printer, &options, true);
        assert_eq!(applied.color, PrintColor::Monochrome);
        assert_eq!(notes.len(), 1, "there was a note: {notes:?}");
    }

    #[test]
    fn a_paper_of_the_driver_is_matched_loosely() {
        let printer = printer_with_paper(&["A4 210 x 297 mm"], false);
        assert!(printer.supports_media(PrintMedia::A4));
        let printer = printer_with_paper(&["210 x 297 mm A4"], false);
        assert!(printer.supports_media(PrintMedia::A4));
    }

    #[test]
    fn a_printer_that_says_nothing_about_the_paper_is_taken_as_supporting_it() {
        let printer = printer_with_paper(&[], false);
        assert!(printer.supports_media(PrintMedia::A4));
    }

    #[test]
    fn the_name_of_a_paper_gives_the_media_back() {
        assert_eq!(media_from_name("A4"), Some(PrintMedia::A4));
        assert_eq!(media_from_name("Letter"), Some(PrintMedia::Letter));
        assert_eq!(media_from_name("A4 210 x 297 mm"), Some(PrintMedia::A4));
        assert_eq!(media_from_name("Something else"), None);
    }
}
