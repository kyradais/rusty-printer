//! The list of the printers of the machine, read with PowerShell.
//!
//! BLUEPRINT §4 says the printers come from `Get-Printer | ConvertTo-Json`, and no Win32
//! enumeration code is written. `Get-Printer` alone does not say what the printer can do, so
//! the fields that are needed for the supervisor are asked for as well:
//!
//! - the state of the printer, so a printer that is offline is not chosen;
//! - the papers of the printer, so a request for a paper the printer does not have is
//!   corrected;
//! - whether the printer can print on both sides.
//!
//! The paper and the duplex come from the DEVMODE of the printer, so they are read with
//! `Get-PrintConfiguration` and `Get-Printer`.

use std::process::Command;

use super::{PrintError, PrinterInfo};

/// The PowerShell that runs the script.
#[cfg(windows)]
const POWERSHELL: &str = "powershell.exe";
#[cfg(not(windows))]
const POWERSHELL: &str = "powershell";

/// The script that reads the printers and writes them as JSON.
///
/// The script asks for the printers and the DEVMODE of each one. A printer whose DEVMODE cannot
/// be read is still in the list, but without the papers and without the duplex, because a
/// printer that cannot be asked about its settings is better than a printer that is not there.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$result = @()
foreach ($p in Get-Printer) {
    $config = $null
    try { $config = Get-PrintConfiguration -PrinterName $p.Name } catch { $config = $null }

    $paper = @()
    $duplex = $false
    $color = $true
    if ($config) {
        if ($config.PSObject.Properties.Name -contains 'PaperSize' -and $config.PaperSize) {
            $paper = @($config.PaperSize)
        }
        if ($config.PSObject.Properties.Name -contains 'Duplexing') {
            $duplex = ($config.Duplexing -ne 'None' -and $config.Duplexing -ne $null)
        }
        if ($config.PSObject.Properties.Name -contains 'Color' -and $config.Color -ne $null) {
            $color = [bool]$config.Color
        }
    }
    $result += [pscustomobject]@{
        Name      = $p.Name
        Driver    = $p.DriverName
        Port      = $p.PortName
        Online    = ($p.PrinterStatus -eq 'Normal' -or $p.WorkOffline -eq $false)
        Paper     = $paper
        Duplex    = $duplex
        Color     = $color
    }
}
$result | ConvertTo-Json -Depth 4 -Compress
"#;

/// Read the printers of the machine.
pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    let output = Command::new(POWERSHELL)
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .output()
        .map_err(|e| PrintError::NotAvailable(format!("PowerShell could not be started: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(PrintError::Failed(format!(
            "the list of the printers failed: {}",
            stderr.trim()
        )));
    }

    let text = String::from_utf8_lossy(&output.stdout);
    parse_printers(&text)
}

/// Turn the JSON of the script into the printers.
///
/// The JSON of `ConvertTo-Json` is one object when there is one printer and a list when there
/// are more, so both are handled here. The function is separate from the running of
/// PowerShell, so it can be tested without Windows.
pub fn parse_printers(text: &str) -> Result<Vec<PrinterInfo>, PrintError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }

    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        PrintError::Failed(format!("the list of the printers is not valid JSON: {e}"))
    })?;

    let items = match value {
        serde_json::Value::Array(items) => items,
        other => vec![other],
    };

    let mut printers = Vec::new();
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };

        let name = object
            .get("Name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if name.is_empty() {
            continue;
        }

        let paper_sizes = object
            .get("Paper")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        printers.push(PrinterInfo {
            name,
            driver: object
                .get("Driver")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            port: object
                .get("Port")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            online: object
                .get("Online")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            paper_sizes,
            duplex_supported: object
                .get("Duplex")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        });
    }

    Ok(printers)
}

/// Turn a number of `DMPAPER_*` into the name of the paper.
///
/// The numbers are the ones of `wingdi.h`. Only the papers that the server offers are
/// recognised, because a name that is not known cannot be sent to SumatraPDF.
pub fn paper_name_from_dmpaper(number: i64) -> Option<&'static str> {
    Some(match number {
        1 => "Letter",
        3 => "Tabloid",
        5 => "Legal",
        6 => "Statement",
        8 => "A3",
        9 => "A4",
        11 => "A5",
        66 => "A2",
        70 => "A6",
        _ => return None,
    })
}

/// The list of the printers, read with PowerShell.
pub struct PowerShellPrinterLister;

impl super::sumatra::PrinterLister for PowerShellPrinterLister {
    fn list(&self) -> Result<Vec<PrinterInfo>, PrintError> {
        list_printers()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_printer_is_read_from_a_single_object() {
        let json = r#"{"Name":"Microsoft Print to PDF","Driver":"Microsoft Print To PDF","Port":"PORTPROMPT:","Online":true,"Paper":["A4","Letter"],"Duplex":false,"Color":true}"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert_eq!(printers.len(), 1);
        assert_eq!(printers[0].name, "Microsoft Print to PDF");
        assert_eq!(printers[0].paper_sizes, vec!["A4", "Letter"]);
        assert!(!printers[0].duplex_supported);
        assert!(printers[0].online);
    }

    #[test]
    fn more_printers_are_read_from_a_list() {
        let json = r#"[{"Name":"A","Driver":"d","Port":"p","Online":true,"Paper":[],"Duplex":true},
                      {"Name":"B","Driver":"d","Port":"p","Online":false,"Paper":[],"Duplex":false}]"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert_eq!(printers.len(), 2);
        assert_eq!(printers[1].name, "B");
        assert!(!printers[1].online);
        assert!(printers[0].duplex_supported);
    }

    #[test]
    fn an_empty_answer_gives_no_printers() {
        let printers = parse_printers("").expect("the empty text is read");
        assert!(printers.is_empty());
    }

    #[test]
    fn a_printer_without_a_name_is_left_out() {
        let json = r#"[{"Name":"","Driver":"d"},{"Name":"Good"}]"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert_eq!(printers.len(), 1);
        assert_eq!(printers[0].name, "Good");
    }

    #[test]
    fn text_that_is_not_json_is_an_error_and_not_a_panic() {
        let error = parse_printers("Get-Printer : the module is not there")
            .expect_err("the text has to be refused");
        assert!(matches!(error, PrintError::Failed(_)), "it was {error:?}");
    }

    #[test]
    fn the_papers_of_wingdi_have_the_right_numbers() {
        assert_eq!(paper_name_from_dmpaper(9), Some("A4"));
        assert_eq!(paper_name_from_dmpaper(1), Some("Letter"));
        assert_eq!(paper_name_from_dmpaper(5), Some("Legal"));
        assert_eq!(paper_name_from_dmpaper(8), Some("A3"));
        assert_eq!(paper_name_from_dmpaper(11), Some("A5"));
        assert_eq!(paper_name_from_dmpaper(70), Some("A6"));
        assert_eq!(paper_name_from_dmpaper(66), Some("A2"));
        assert_eq!(paper_name_from_dmpaper(3), Some("Tabloid"));
        assert_eq!(paper_name_from_dmpaper(6), Some("Statement"));
        assert_eq!(paper_name_from_dmpaper(999), None);
    }
}
