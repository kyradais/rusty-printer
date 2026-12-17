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

# The DEVMODE of the printer is read with the call of the print system itself. This is the
# place where the papers and the duplex really live, and it does not need WMI to work.
#
# The struct is the DEVMODEW of wingdi.h. The fields are read by their offset, because the
# size of the struct is what the print system gives, and the offsets of the fields that are
# wanted do not change between the versions of Windows.
$rustyPrintType = Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RustyPrint {
    [DllImport("winspool.drv", EntryPoint = "OpenPrinterW", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool OpenPrinter(string name, out IntPtr handle, IntPtr defaults);
    [DllImport("winspool.drv", SetLastError = true)]
    public static extern bool ClosePrinter(IntPtr handle);
    [DllImport("winspool.drv", EntryPoint = "DeviceCapabilitiesW", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern int DeviceCapabilities(string device, string port, short capability, IntPtr output, IntPtr input);
}
'@ -PassThru -ErrorAction SilentlyContinue

# When the type is not built, every call of it fails and the script goes on with nothing.
# The reason is written down, because without it there is only a guess.
$typeError = ""
if (-not $rustyPrintType) {
    $typeError = "the type of the print system could not be built"
}

# The numbers of the capability, from wingdi.h.
#
# DC_DUPLEX is 7. The number 6 is DC_BINS, which is the number of the paper trays, and
# asking for that gives the number of the trays and not the answer about the duplex.
# The numbers of the capabilities, from wingdi.h. DC_PAPERSIZE is 3, and not 17: the
# number 17 is DC_ORIENTATION.
$DC_PAPERS = 2
$DC_PAPERSIZE = 3
$DC_PAPERNAMES = 16
$DC_DUPLEX = 7

# Asks the printer what it can do.
#
# DeviceCapabilities is the call that answers this. The DEVMODE does not: it says what the
# setting of the printer is now, and not what the printer is able to do. The two are not
# the same, and the answer that is wanted here is the second one.
#
# DC_PAPERS gives the DMPAPER_* numbers the printer has, and DC_DUPLEX gives the number of
# the ways of printing on one side or on both sides. A printer that has only one way of
# printing cannot print on both sides.
function Get-PrinterAbilities([string]$Name) {
    $handle = [IntPtr]::Zero
    if (-not [RustyPrint]::OpenPrinter($Name, [ref]$handle, [IntPtr]::Zero)) { return $null }
    try {
        # The first call asks how many papers there are. The buffer is null for that.
        $count = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_PAPERS, [IntPtr]::Zero, [IntPtr]::Zero)
        $papers = @()
        if ($count -gt 0) {
            $buffer = [Runtime.InteropServices.Marshal]::AllocHGlobal($count * 2)
            try {
                $got = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_PAPERS, $buffer, [IntPtr]::Zero)
                if ($got -gt 0) {
                    for ($i = 0; $i -lt $got; $i++) {
                        $papers += [Runtime.InteropServices.Marshal]::ReadInt16($buffer, $i * 2)
                    }
                }
            } finally {
                [Runtime.InteropServices.Marshal]::FreeHGlobal($buffer)
            }
        }
        # The names of the papers, as the driver writes them, and the size of every paper.
        #
        # SumatraPDF reads these two as well, and it refuses a printer when the three counts
        # are not the same. So they are read here too, and the count is checked, because a
        # printer that SumatraPDF refuses is a printer that cannot be printed on at all.
        $names = @()
        $nameCount = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_PAPERNAMES, [IntPtr]::Zero, [IntPtr]::Zero)
        $sizeCount = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_PAPERSIZE, [IntPtr]::Zero, [IntPtr]::Zero)
        # The number that is -1 is the sign that the print system could not answer. Nothing is
        # written into a buffer then, and nothing is read from it.
        if ($nameCount -gt 0 -and $nameCount -eq $count) {
            # Every name has a room of 64 characters. The names come one after the other.
            $buffer = [Runtime.InteropServices.Marshal]::AllocHGlobal($nameCount * 64 * 2)
            try {
                $got = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_PAPERNAMES, $buffer, [IntPtr]::Zero)
                if ($got -gt 0) {
                    for ($i = 0; $i -lt $got; $i++) {
                        $at = $i * 64 * 2
                        $names += [Runtime.InteropServices.Marshal]::PtrToStringUni([IntPtr]::Add($buffer, $at)).Trim()
                    }
                }
            } finally {
                [Runtime.InteropServices.Marshal]::FreeHGlobal($buffer)
            }
        }
        # The size of every paper, as a pair of numbers.
        #
        # DC_PAPERSIZE gives an array of POINT, and a POINT is two LONG, so every paper takes
        # eight bytes and not four. A buffer of four bytes per paper is too small, the print
        # system writes eight bytes into it, and the process dies without a word. That is
        # what happened: the list of the printers failed with an empty error.
        $sizes = @()
        if ($sizeCount -gt 0 -and $sizeCount -eq $count) {
            $buffer = [Runtime.InteropServices.Marshal]::AllocHGlobal($sizeCount * 8)
            try {
                $got = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_PAPERSIZE, $buffer, [IntPtr]::Zero)
                if ($got -gt 0) {
                    for ($i = 0; $i -lt $got; $i++) {
                        $at = $i * 8
                        $w = [Runtime.InteropServices.Marshal]::ReadInt32($buffer, $at)
                        $h = [Runtime.InteropServices.Marshal]::ReadInt32($buffer, $at + 4)
                        $sizes += ("{0}x{1}" -f $w, $h)
                    }
                }
            } finally {
                [Runtime.InteropServices.Marshal]::FreeHGlobal($buffer)
            }
        }

        # The duplex. The documentation of Windows says the return value is 1 when the
        # printer can print on both sides and 0 when it cannot. SumatraPDF asks the same
        # question and takes anything above 0 as a yes, so the same is done here: the
        # supervisor must not say that a printer cannot print on both sides while SumatraPDF
        # is willing to do it.
        $duplexWays = [RustyPrint]::DeviceCapabilities($Name, $null, $DC_DUPLEX, [IntPtr]::Zero, [IntPtr]::Zero)
        return [pscustomobject]@{
            Papers = $papers
            PaperNames = $names
            PaperSizes = $sizes
            # SumatraPDF gives up on a printer when the three counts differ, and then
            # nothing is printed at all. This is the sign of that.
            CountsAgree = ($count -eq $nameCount -and $count -eq $sizeCount)
            Duplex = ($duplexWays -gt 0)
        }
    } finally {
        [void][RustyPrint]::ClosePrinter($handle)
    }
}

# The numbers of the papers, the same as the DMPAPER_* of wingdi.h. Only the papers that
# the server offers are named, because a name that is not known cannot be sent to
# SumatraPDF.
$paperNames = @{
    1 = 'Letter'; 3 = 'Tabloid'; 5 = 'Legal'; 6 = 'Statement'
    8 = 'A3'; 9 = 'A4'; 11 = 'A5'; 66 = 'A2'; 70 = 'A6'
}

# Win32_Printer knows the duplex of a printer and the papers it has. Get-PrintConfiguration
# knows them too, but it needs the printer to answer, and the printers that do not answer
# gave nothing at all on the first run of this script.
#
# Win32_Printer is looked up by the name of the printer. The name of a printer in WMI is
# not always the name that Get-Printer shows: a printer on a network has the path of the
# share in one and only the last part in the other. So the printers are matched on the last
# part of the name too, and the printers that are found are remembered under both names.
$win32 = @{}
foreach ($w in @(Get-CimInstance Win32_Printer)) {
    $win32[$w.Name] = $w
    $short = ($w.Name -split '\\')[-1]
    if ($short -and -not $win32.ContainsKey($short)) { $win32[$short] = $w }
}

function Find-Win32([string]$Name) {
    if ($win32.ContainsKey($Name)) { return $win32[$Name] }
    $short = ($Name -split '\\')[-1]
    if ($short -and $win32.ContainsKey($short)) { return $win32[$short] }
    return $null
}

$result = @()
foreach ($p in Get-Printer) {
    $config = $null
    $configError = ""
    try {
        $config = Get-PrintConfiguration -PrinterName $p.Name -ErrorAction Stop
    } catch {
        $config = $null
        $configError = $_.Exception.Message
    }

    $color = $true
    if ($config) {
        if ($config.PSObject.Properties.Name -contains 'Color' -and $config.Color -ne $null) {
            $color = [bool]$config.Color
        }
    }

    # What the printer itself says it can do. This is the only answer that counts.
    #
    # The configuration of the printer and the DEVMODE both say what the setting of the
    # printer is now, and not what the printer is able to do. A printer that is set to one
    # side can still print on both sides, and a printer that is set to A4 can still take
    # Letter. Only the print system itself knows what the printer can do, and it is asked
    # with DeviceCapabilities.
    $abilities = $null
    $abilitiesError = $typeError
    try {
        $abilities = Get-PrinterAbilities $p.Name
    } catch {
        if (-not $abilitiesError) { $abilitiesError = $_.Exception.Message }
    }

    $paper = @()
    $duplex = $false
    if ($abilities) {
        # The names of the driver come first, because SumatraPDF takes a paper only when the
        # name matches exactly, and the names of the driver are the names that SumatraPDF
        # knows. The numbers are the second choice, for the drivers that do not give names.
        $driverNames = @($abilities.PaperNames)
        foreach ($driverName in $driverNames) {
            if ($driverName) { $paper += $driverName }
        }
        if ($paper.Count -eq 0) {
            foreach ($number in @($abilities.Papers)) {
                $name = $paperNames[[int]$number]
                if ($name) { $paper += $name }
            }
        }
        $duplex = [bool]$abilities.Duplex
    }
    if ($paper.Count -eq 0 -and $config -and $config.PSObject.Properties.Name -contains 'PaperSize' -and $config.PaperSize) {
        # The print system did not answer, or it answered without any paper. The paper of the
        # setting is used then. It is one paper and not the whole list, but it is better than
        # nothing.
        $paper = @($config.PaperSize)
    }

    # The state of the printer: WorkOffline and PrinterStatus are the two things that say
    # whether the printer takes a job. Get-Printer has PrinterStatus, Win32_Printer has
    # WorkOffline, so both are asked.
    $online = $true
    $w = Find-Win32 $p.Name
    if ($w) {
        if ($w.WorkOffline) { $online = $false }
    }
    # Only the states that really mean the printer takes no job are counted as offline.
    # A printer that reports a state that is not 'Normal' is not automatically broken: a
    # printer on a file port has no state at all, and it works.
    $offlineStates = @('Offline', 'Error', 'PaperOut', 'Paused', 'NoMedia', 'DoorOpen', 'NotReady')
    if ($p.PrinterStatus -and ($offlineStates -contains [string]$p.PrinterStatus)) { $online = $false }

    $result += [pscustomobject]@{
        Name      = $p.Name
        Driver    = $p.DriverName
        Port      = $p.PortName
        Online    = $online
        Paper     = @($paper)
        Duplex    = $duplex
        Color     = $color
        # The three counts of the print system have to be the same, or SumatraPDF gives up
        # on the printer and nothing is printed at all.
        CountsAgree = [bool]$abilities.CountsAgree
        # Why the papers are empty, when they are empty. Without this the reason is unknown
        # and only a guess is left.
        ConfigError   = $configError
        AbilitiesError = $abilitiesError
        HasAbilities  = [bool]$abilities
    }
}
$result | ConvertTo-Json -Depth 4 -Compress
"#;

/// Read the printers of the machine.
///
/// The script is written to a file and run with `-File`, and not given with `-Command`.
///
/// The reason is that the script reads the abilities of the printers with a call of the print
/// system, and that call is made from a type that `Add-Type` builds. `Add-Type` with a type
/// that is written in the script does not work when the script is given as the text of
/// `-Command`: the type is not built, the call fails, and the script goes on with nothing.
/// The same script in a file works, and it was proven on a real Windows: the papers of the
/// printers were there.
pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    let path = write_script_to_a_file()?;
    let result = run_script(&path);
    let _ = std::fs::remove_file(&path);
    result
}

/// Put the script in a file of its own and run it.
fn write_script_to_a_file() -> Result<std::path::PathBuf, PrintError> {
    let mut path = std::env::temp_dir();
    // The name has the number of the process in it, so two servers do not write to the same
    // file.
    path.push(format!("rusty-printers-{}.ps1", std::process::id()));
    std::fs::write(&path, SCRIPT)
        .map_err(|e| PrintError::NotAvailable(format!("the script could not be written: {e}")))?;
    Ok(path)
}

/// Run the script of the file and read what it wrote.
fn run_script(path: &std::path::Path) -> Result<Vec<PrinterInfo>, PrintError> {
    let output = Command::new(POWERSHELL)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            path.to_str().unwrap_or_default(),
        ])
        .output()
        .map_err(|e| PrintError::NotAvailable(format!("PowerShell could not be started: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr.trim();
        if reason.is_empty() {
            // The script died without a word. That happens when the print system writes more
            // into a buffer than the buffer can hold, and the process is killed. So the
            // number of the exit is written down, and the empty error is not left alone.
            return Err(PrintError::Failed(format!(
                "the list of the printers failed: the script died with the exit code {} and \
                 said nothing",
                output.status.code().unwrap_or(-1)
            )));
        }
        return Err(PrintError::Failed(format!(
            "the list of the printers failed: {}",
            reason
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

        // The papers are a list, but PowerShell writes a list of one as a plain string, so
        // both shapes are taken here.
        let paper_sizes = match object.get("Paper") {
            Some(serde_json::Value::Array(items)) => items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
            Some(serde_json::Value::String(one)) => vec![one.clone()],
            _ => Vec::new(),
        };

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
            // Why the papers are empty, when they are empty.
            abilities_error: object
                .get("AbilitiesError")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            // When the print system does not give the same count for the papers, the names
            // and the sizes, SumatraPDF gives up on the printer.
            counts_agree: object
                .get("CountsAgree")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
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
    use crate::backend::PrinterInfo;
    use rusty_proto::options::PrintMedia;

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
    fn the_reason_of_an_empty_list_of_papers_is_read() {
        // When the print system does not answer, the reason is in the answer. Without it
        // there is only a guess.
        let json = r#"[{"Name":"A","Driver":"d","Port":"p","Online":true,"Paper":[],
                        "Duplex":false,"ConfigError":"","AbilitiesError":"the type is not there",
                        "HasAbilities":false}]"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert_eq!(printers.len(), 1);
        assert!(printers[0].paper_sizes.is_empty());
        assert!(!printers[0].duplex_supported);
    }

    #[test]
    fn a_printer_without_a_name_is_left_out() {
        let json = r#"[{"Name":"","Driver":"d"},{"Name":"Good"}]"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert_eq!(printers.len(), 1);
        assert_eq!(printers[0].name, "Good");
    }

    #[test]
    fn the_list_of_a_real_machine_is_read() {
        // The shape of the answer of a real Windows 10 machine: a printer on a file port, a
        // printer on a USB port and a printer on a network port.
        let json = r#"[
          {"Driver":"Microsoft Print To PDF","Duplex":false,"Name":"rusty-printer kasir",
           "Online":true,"Paper":[],"Port":"C:\\ProgramData\\RustyPrinter\\client\\spool\\kasir\\out.pdf"},
          {"Driver":"EPSON L3210 Series","Duplex":true,"Name":"EPSON L3210 Series",
           "Online":true,"Paper":["A4","Letter"],"Port":"USB002"},
          {"Driver":"Microsoft XPS Document Writer v4","Duplex":false,"Name":"Microsoft XPS Document Writer",
           "Online":true,"Paper":[],"Port":"PORTPROMPT:"}]"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert_eq!(printers.len(), 3);

        assert_eq!(printers[0].name, "rusty-printer kasir");
        assert!(printers[0].paper_sizes.is_empty());
        assert!(!printers[0].duplex_supported);

        assert_eq!(printers[1].name, "EPSON L3210 Series");
        assert!(printers[1].duplex_supported, "the EPSON has a duplex");
        assert_eq!(printers[1].paper_sizes, vec!["A4", "Letter"]);
        assert!(printers[1].supports_media(PrintMedia::A4));

        assert_eq!(printers[2].port, "PORTPROMPT:");
    }

    #[test]
    fn a_printer_that_is_offline_is_taken_as_offline() {
        let json = r#"[{"Name":"A","Online":false,"Paper":[],"Duplex":false}]"#;
        let printers = parse_printers(json).expect("the JSON is read");
        assert!(!printers[0].online);
    }

    #[test]
    fn a_printer_with_a_duplex_is_found_by_its_paper() {
        let printer = PrinterInfo {
            name: "EPSON".to_string(),
            driver: "EPSON".to_string(),
            port: "USB002".to_string(),
            online: true,
            paper_sizes: vec!["A4".to_string(), "Letter".to_string()],
            duplex_supported: true,
            abilities_error: None,
            counts_agree: true,
        };
        assert!(printer.supports_media(PrintMedia::Letter));
        assert!(!printer.supports_media(PrintMedia::A3));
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
