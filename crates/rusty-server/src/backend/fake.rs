//! The print backend that does not print.
//!
//! It copies the document into a folder instead of printing it, so the queue, the option
//! mapping and the tests can run on Linux and in CI, where there is no printer and no Windows
//! (BLUEPRINT §4: "every Windows-facing trait has a cross-platform fake").

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;

use rusty_proto::options::PrintOptions;

use super::{supervise, PrintBackend, PrintError, PrintResult, PrinterInfo};

/// The backend that writes the document into a folder.
pub struct FakePrintBackend {
    /// The folder the documents are written into.
    output: PathBuf,
    /// The printers this backend pretends to have.
    printers: Vec<PrinterInfo>,
    /// What the last print did, so a test can look at it.
    last: Mutex<Option<(String, PrintOptions)>>,
    /// How many documents were written, so two prints do not write to the same file.
    count: AtomicU64,
}

impl FakePrintBackend {
    /// A backend that writes into the folder given.
    pub fn new(output: impl Into<PathBuf>) -> Self {
        FakePrintBackend {
            output: output.into(),
            printers: vec![PrinterInfo {
                name: "Fake Printer".to_string(),
                driver: "Fake".to_string(),
                port: "FILE:".to_string(),
                online: true,
                paper_sizes: vec!["A4".to_string(), "Letter".to_string()],
                duplex_supported: true,
                abilities_error: None,
                counts_agree: true,
            }],
            last: Mutex::new(None),
            count: AtomicU64::new(0),
        }
    }

    /// The folder the documents are written into.
    pub fn output(&self) -> &Path {
        &self.output
    }

    /// What the last print did.
    pub fn last_print(&self) -> Option<(String, PrintOptions)> {
        self.last.lock().ok().and_then(|guard| guard.clone())
    }
}

impl PrintBackend for FakePrintBackend {
    fn list_printers(&self) -> Result<Vec<PrinterInfo>, PrintError> {
        Ok(self.printers.clone())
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
        let info = self
            .printers
            .iter()
            .find(|p| p.name == printer)
            .ok_or_else(|| PrintError::UnknownPrinter(printer.to_string()))?;

        let (applied, notes) = supervise(info, options, false);

        std::fs::create_dir_all(&self.output)
            .map_err(|e| PrintError::Failed(format!("the output folder could not be made: {e}")))?;

        // The name is a number and not the name of the document, so nothing that comes from
        // outside can end up in a path. The number is counted up, because two prints that
        // happen at the same time would otherwise write to the same file.
        let name = format!(
            "printed-{}-{}.pdf",
            std::process::id(),
            self.count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let target = self.output.join(name);
        std::fs::copy(document, &target)
            .map_err(|e| PrintError::Failed(format!("the document could not be copied: {e}")))?;

        if let Ok(mut guard) = self.last.lock() {
            *guard = Some((printer.to_string(), applied));
        }

        let detail = if notes.is_empty() {
            format!("the document was written to {}", target.display())
        } else {
            format!(
                "the document was written to {}, changed: {}",
                target.display(),
                notes.join("; ")
            )
        };
        Ok(PrintResult { applied, detail })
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

    #[test]
    fn the_document_ends_up_in_the_output_folder() {
        // The name of the folder has the name of the test in it, because the tests of this
        // file run at the same time and they would take each other's folder away.
        let dir = std::env::temp_dir().join(format!(
            "rusty-fake-{}-in-the-output-folder",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let source = dir.join("source.pdf");
        std::fs::create_dir_all(&dir).expect("the folder is made");
        std::fs::write(&source, b"%PDF-1.4").expect("the file is written");

        let backend = FakePrintBackend::new(dir.join("out"));
        let result = backend
            .print("Fake Printer", &source, &PrintOptions::default())
            .expect("the print works");

        let written: Vec<_> = std::fs::read_dir(backend.output())
            .expect("the output folder is there")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(written.len(), 1);
        assert_eq!(result.applied, PrintOptions::default());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_printer_that_is_not_there_is_refused() {
        let dir =
            std::env::temp_dir().join(format!("rusty-fake-{}-no-such-printer", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the folder is made");
        let source = dir.join("source.pdf");
        std::fs::write(&source, b"%PDF-1.4").expect("the file is written");

        let backend = FakePrintBackend::new(dir.join("out"));
        let error = backend
            .print("no such printer", &source, &PrintOptions::default())
            .expect_err("the print has to fail");
        assert!(
            matches!(error, PrintError::UnknownPrinter(_)),
            "it was {error:?}"
        );
    }
}
