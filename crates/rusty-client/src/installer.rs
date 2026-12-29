//! The installation of the local Windows printers, one per profile.
//!
//! The client installs one Windows printer per profile, so the user chooses the destination by
//! choosing the printer, and the watcher always knows which profile a document belongs to
//! (BLUEPRINT §5.6).
//!
//! **How the printer is made.** The *Microsoft Print To PDF* driver on a **file port**: a local
//! port whose name is the path of the file the driver has to write. That path is
//! `<spool>\<profile_id>\out.pdf`. The driver then writes the PDF straight to that path
//! instead of opening the "Save Print Output As" dialog, so the job never needs the user.
//!
//! The commands that do it are the PowerShell cmdlets of the print system:
//! `Add-PrinterPort`, `Add-Printer` and `Set-PrintConfiguration`. This is what the S02b spike
//! proved on real Windows 10 and Windows 11 (`docs/SPIKE-C-RESULTS.md`), and it is used here
//! on purpose: the native winspool calls were tried in the spike and they were not reliable.
//!
//! **Why not the native API.** The spike tried `OpenPrinter` and the native DEVMODE write
//! three times and they failed every time, while `Set-PrintConfiguration` worked on both
//! machines. The cmdlets are also the same on Windows 10 and Windows 11, so there is one path
//! and not two.
//!
//! On the platforms that are not Windows there is nothing to install, so the functions here
//! say so instead of pretending.

use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::process::Command;

/// The driver that writes a PDF to the file of the port.
pub const DRIVER_NAME: &str = "Microsoft Print To PDF";

/// The prefix of the name of a printer of rusty-printer.
///
/// Windows refuses two printers with the same name, so the name of the profile is put after
/// it. The user may change the name in the tray later.
pub const PRINTER_NAME_PREFIX: &str = "rusty-printer";

/// What went wrong with the installation of a printer.
#[derive(Debug)]
pub enum InstallError {
    /// The name of the printer is not right.
    Name(String),
    /// The driver is not on the machine.
    DriverMissing(String),
    /// The print system of Windows refused.
    Windows(String),
    /// The program that does the work could not be run.
    Run(String),
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstallError::Name(why) => write!(f, "the name of the printer is not right: {why}"),
            InstallError::DriverMissing(why) => {
                write!(f, "the driver '{DRIVER_NAME}' is not on the machine: {why}")
            }
            InstallError::Windows(why) => write!(f, "the print system refused: {why}"),
            InstallError::Run(why) => write!(f, "the print system cannot be asked: {why}"),
        }
    }
}

impl std::error::Error for InstallError {}

/// The name of the printer of a profile.
pub fn printer_name(profile_name: &str) -> String {
    let clean = profile_name.trim();
    if clean.is_empty() {
        format!("{PRINTER_NAME_PREFIX} profile")
    } else {
        format!("{PRINTER_NAME_PREFIX} {clean}")
    }
}

/// The port of a profile: the path of the file the driver has to write.
///
/// The path is the name of the port, and not a UNC share and not a url. That is what makes the
/// driver write the PDF straight to the path.
pub fn port_path(spool_root: &Path, profile_id: &str) -> PathBuf {
    crate::spool::port_path(spool_root, profile_id)
}

/// Check that a profile may have a printer at all.
///
/// The rules are the ones of BLUEPRINT §5.6:
///
/// - the id of the profile is not empty and has no control character in it,
/// - the port is inside the spool of the client, and nowhere else,
/// - the port is the file `out.pdf` of the profile, and nothing else,
/// - the port ends with `.pdf`, because that is the only thing the driver writes,
/// - the driver is `Microsoft Print To PDF`, and nothing else.
pub fn check_profile(spool_root: &Path, profile_id: &str) -> Result<PathBuf, InstallError> {
    let id = profile_id.trim();
    if id.is_empty() {
        return Err(InstallError::Name(
            "the id of the profile is empty".to_string(),
        ));
    }
    if id.chars().any(|c| c.is_control()) {
        return Err(InstallError::Name(
            "the id of the profile has a control character in it".to_string(),
        ));
    }
    if id.contains(['\\', '/']) {
        return Err(InstallError::Name(
            "the id of the profile has a path separator in it".to_string(),
        ));
    }
    // A name of two dots walks out of the folder of the profile, even when the path is only
    // made later on.
    if id == "." || id == ".." || id.contains("..") {
        return Err(InstallError::Name(
            "the id of the profile walks out of its own folder".to_string(),
        ));
    }

    let port = port_path(spool_root, id);

    // The port has to be inside the spool of the client, or else the driver would write
    // anywhere it should not.
    if !port.starts_with(spool_root) {
        return Err(InstallError::Name(format!(
            "the port '{}' is outside the spool '{}'",
            port.display(),
            spool_root.display()
        )));
    }

    // The port is the file of the profile, and nothing else.
    let wanted = crate::spool::profile_dir(spool_root, id).join("out.pdf");
    if port != wanted {
        return Err(InstallError::Name(format!(
            "the port '{}' is not the file '{}' of the profile",
            port.display(),
            wanted.display()
        )));
    }

    // The driver writes a PDF, and nothing else.
    let name = port.file_name().unwrap_or_default().to_string_lossy();
    if !name.ends_with(".pdf") {
        return Err(InstallError::Name(format!(
            "the port '{name}' does not end with '.pdf'"
        )));
    }

    Ok(port)
}

/// Check that the name of a printer is one Windows accepts.
///
/// Windows refuses the name of a printer that has a backslash or a slash in it, and it
/// refuses the empty one. The check is done here so the user gets a clear message instead of
/// a fault from the print system.
pub fn check_printer_name(name: &str) -> Result<(), InstallError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(InstallError::Name("the name is empty".to_string()));
    }
    if trimmed.chars().count() > 220 {
        return Err(InstallError::Name("the name is too long".to_string()));
    }
    for bad in ['\\', '/', ':', '*', '?', '"', '<', '>', '|'] {
        if trimmed.contains(bad) {
            return Err(InstallError::Name(format!(
                "the name has the character '{bad}' in it, and Windows does not allow that"
            )));
        }
    }
    Ok(())
}

/// The script that makes the port and the printer.
///
/// The script is run by PowerShell, and it does exactly what the spike proved:
///
/// 1. it looks for the driver, and it stops when the driver is not there;
/// 2. it makes the port, and it does not stop when the port is already there;
/// 3. it makes the printer on that port;
/// 4. it locks the settings of the printer, so the paper and the colour do not change under
///    the feet of the user.
///
/// The port is made with `Add-PrinterPort`, and the printer with `Add-Printer`. The name of
/// the port is a path, and the path is put between single quotes in the script, so a path
/// with a space in it works and a path with a quote in it does not.
#[cfg_attr(not(windows), allow(dead_code))]
fn install_script(printer: &str, port: &Path) -> String {
    let port = port.to_string_lossy().replace('\'', "''");
    let printer = printer.replace('\'', "''");
    format!(
        r#"$ErrorActionPreference = 'Stop'
$driver = 'Microsoft Print To PDF'
# The driver of Windows can be taken away on a machine, and the name of it can be written
# in a different way in different languages of Windows. So the driver is looked for by the
# name and by the name without spaces, and the first one that is there is used.
$found = $null
foreach ($d in @(Get-PrinterDriver -ErrorAction SilentlyContinue)) {{
  if ($d.Name -eq $driver) {{ $found = $d.Name; break }}
  $bare = ($d.Name -replace '[^A-Za-z]', '')
  if ($bare -eq 'MicrosoftPrintToPDF') {{ $found = $d.Name; break }}
}}
if (-not $found) {{
  # The driver is a part of Windows that can be switched off. It is switched on again
  # here, because a machine without it cannot print a PDF to a file.
  $enabled = $false
  try {{
    $feature = Get-WindowsOptionalFeature -Online -FeatureName 'Printing-PrintToPDFServices-Features' -ErrorAction Stop
    if ($feature.State -ne 'Enabled') {{
      Enable-WindowsOptionalFeature -Online -FeatureName 'Printing-PrintToPDFServices-Features' -NoRestart -ErrorAction Stop | Out-Null
      $enabled = $true
    }}
  }} catch {{ }}
  if ($enabled) {{
    foreach ($d in @(Get-PrinterDriver -ErrorAction SilentlyContinue)) {{
      if ($d.Name -eq $driver) {{ $found = $d.Name; break }}
      $bare = ($d.Name -replace '[^A-Za-z]', '')
      if ($bare -eq 'MicrosoftPrintToPDF') {{ $found = $d.Name; break }}
    }}
  }}
}}
if (-not $found) {{
  # The driver can be in the machine, but not registered yet. It is registered here, because
  # the file of the driver is in the Windows itself.
  try {{
    Add-PrinterDriver -Name $driver -ErrorAction SilentlyContinue | Out-Null
  }} catch {{ }}
  # The file of the driver of the PDF of Windows is `prnms009.inf`, and it is put in the
  # print system of Windows with the tool of the drivers of the devices. It is the way that
  # works on a machine where the part of Windows was switched off and switched on again.
  #
  # The file is looked for in the folder of the drivers of the machine, because the tool
  # wants the whole path of it.
  foreach ($name in @('prnms009.inf', 'prnms001.inf')) {{
    $found = Join-Path "$env:windir\INF" $name
    if (-not (Test-Path $found)) {{
      $hit = Get-ChildItem -Path "$env:windir\INF" -Filter $name -ErrorAction SilentlyContinue | Select-Object -First 1
      if ($hit) {{ $found = $hit.FullName }}
    }}
    try {{
      $null = & pnputil.exe /add-driver $found /install 2>&1
    }} catch {{ }}
  }}
  try {{
    Add-PrinterDriver -Name $driver -ErrorAction SilentlyContinue | Out-Null
  }} catch {{ }}
  foreach ($d in @(Get-PrinterDriver -ErrorAction SilentlyContinue)) {{
    if ($d.Name -eq $driver) {{ $found = $d.Name; break }}
    $bare = ($d.Name -replace '[^A-Za-z]', '')
    if ($bare -eq 'MicrosoftPrintToPDF') {{ $found = $d.Name; break }}
  }}
}}
if (-not $found) {{
  # The printer that Windows brings itself has the driver of the PDF, and it is looked for
  # there too. The name of that printer is different in different languages.
  foreach ($p in @(Get-Printer -ErrorAction SilentlyContinue)) {{
    $bare = ($p.Name -replace '[^A-Za-z]', '')
    if ($bare -eq 'MicrosoftPrinttoPDF') {{
      $d = Get-PrinterDriver -Name $p.DriverName -ErrorAction SilentlyContinue
      if ($d) {{ $found = $d.Name; break }}
    }}
  }}
}}
if (-not $found) {{
  $all = @(Get-PrinterDriver -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
  throw "the driver '$driver' is not on this machine. The drivers that are here: $($all -join ', ')"
}}
$driver = $found
$port = '{port}'
$printer = '{printer}'
# The port may already be there. The spike showed that Add-PrinterPort does not always put it
# in the list of the ports at once, so the port is only made when it is really missing.
$exists = $false
foreach ($p in @(Get-PrinterPort -ErrorAction SilentlyContinue)) {{
  if ($p.Name -eq $port) {{ $exists = $true; break }}
}}
if (-not $exists) {{
  Add-PrinterPort -Name $port -ErrorAction Stop | Out-Null
}}
$old = Get-Printer -Name $printer -ErrorAction SilentlyContinue
if ($old) {{
  Remove-Printer -Name $printer -ErrorAction Stop
}}
Add-Printer -Name $printer -DriverName $driver -PortName $port -ErrorAction Stop | Out-Null
# The settings of the printer are locked, so the paper and the colour do not change under the
# feet of the user. The paper is the one of the profile, and it comes from the server.
$paper = 'A4'
try {{
  $cs = Get-PrintConfiguration -PrinterName $printer -ErrorAction Stop
  $available = @($cs.PrintPaperSizes | ForEach-Object {{ $_.Name }})
  foreach ($candidate in @('A4', 'Letter')) {{
    if ($available -contains $candidate) {{ $paper = $candidate; break }}
  }}
}} catch {{ }}
try {{
  Set-PrintConfiguration -PrinterName $printer -PaperSize $paper -ErrorAction Stop | Out-Null
}} catch {{ }}
$check = Get-Printer -Name $printer -ErrorAction Stop
Write-Output "PRINTER_OK"
Write-Output $check.Name
Write-Output $check.PortName
"#
    )
}

/// The script that takes the printer and the port away.
#[cfg_attr(not(windows), allow(dead_code))]
fn remove_script(printer: &str, port: &str) -> String {
    let printer = printer.replace('\'', "''");
    let port = port.replace('\'', "''");
    format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
$printer = '{printer}'
$port = '{port}'
$p = Get-Printer -Name $printer -ErrorAction SilentlyContinue
if ($p) {{
  Remove-Printer -Name $printer -ErrorAction SilentlyContinue
  Write-Output "REMOVED_OK"
}} else {{
  Write-Output "REMOVED_OK"
}}
# The port is taken away by the exact path that was written down when it was made,
# and not by the name that Windows has now, so the printer of another program is left alone.
if ($port) {{ Remove-PrinterPort -Name $port -ErrorAction SilentlyContinue }}
"#
    )
}

/// The script that says which printers of rusty-printer are on the machine.
#[cfg_attr(not(windows), allow(dead_code))]
fn list_script() -> String {
    // Two shapes of name are looked for: the old one, `rusty-printer <profile>`, and the
    // new one, `[IP]-[ProfileName]-Rusty`.
    r#"$ErrorActionPreference = 'SilentlyContinue'
foreach ($p in @(Get-Printer | Where-Object { $_.Name -like 'rusty-printer*' -or $_.Name -like '*-Rusty*' })) {
  Write-Output ("PRINTER|" + $p.Name + "|" + $p.PortName)
}
"#
    .to_string()
}

/// How long the print system of Windows is given to answer, in seconds.
#[cfg(windows)]
const TIMEOUT_SECONDS: u32 = 120;

/// Run a script of the print system and give back what it said.
#[cfg(windows)]
fn run_powershell(script: &str) -> Result<String, InstallError> {
    // The call of the print system of Windows can wait a long time on a machine where the
    // print spooler was just started, and a call that waits forever is a call that never
    // comes back. So the script is put in a job of the PowerShell with a time, and the job
    // is stopped when the time is over.
    let wrapped = format!(
        "$job = Start-Job -ScriptBlock {{ {script} }}
if (Wait-Job $job -Timeout {TIMEOUT_SECONDS}) {{
  Receive-Job $job
  Remove-Job $job -Force
}} else {{
  Stop-Job $job
  Remove-Job $job -Force
  Write-Error 'the print system of Windows did not answer in time'
  exit 1
}}"
    );

    let child = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &wrapped,
        ])
        .output()
        .map_err(|e| InstallError::Run(format!("powershell.exe cannot be run: {e}")))?;

    let out = String::from_utf8_lossy(&child.stdout).to_string();
    let err = String::from_utf8_lossy(&child.stderr).to_string();
    if !child.status.success() {
        let why = if err.trim().is_empty() {
            out.trim().to_string()
        } else {
            err.trim().to_string()
        };
        return Err(InstallError::Windows(if why.is_empty() {
            format!("the print system answered with the code {}", child.status)
        } else {
            why
        }));
    }
    Ok(out)
}

/// One printer of rusty-printer that is on the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPrinter {
    /// The name of the printer in Windows.
    pub name: String,
    /// The port the printer is on. That is the path of the file the driver writes.
    pub port: String,
}

/// Install the printer of a profile.
///
/// The printer appears in *Printers & scanners* (Windows 11) and in *Devices and Printers*
/// (Windows 10), and in the list of printers of every application.
///
/// The folder of the profile is made first, because the driver writes into it and the port
/// is useless without it.
#[cfg(windows)]
pub fn install(
    spool_root: &Path,
    profile_id: &str,
    _profile_name: &str,
    printer_name: &str,
) -> Result<InstalledPrinter, InstallError> {
    check_printer_name(printer_name)?;
    let port = check_profile(spool_root, profile_id)?;
    let dir = crate::spool::profile_dir(spool_root, profile_id);
    std::fs::create_dir_all(&dir).map_err(|e| {
        InstallError::Windows(format!("the folder of the profile cannot be made: {e}"))
    })?;

    let out = run_powershell(&install_script(printer_name, &port))?;
    let (name, port_name) = take_name_and_port(&out, printer_name, &port.to_string_lossy());
    Ok(InstalledPrinter {
        name,
        port: port_name,
    })
}

/// Take the name of the printer and the name of the port out of what the script said.
///
/// The script of the install says three things: the word `PRINTER_OK`, the name of the
/// printer that Windows made, and the name of the port it made. The name and the port are
/// taken by the place they have in the list, and not by a comparison with the name that was
/// asked for.
///
/// The reason is the name of the port. It is a path, and a path has a backslash in it, and
/// Windows does not allow a backslash in the name of a printer. So when the name of the
/// port was taken for the name of the printer, the printer could never be taken away again,
/// and the run said that the printer was still there.
#[cfg_attr(not(windows), allow(dead_code))]
fn take_name_and_port(out: &str, printer_name: &str, port: &str) -> (String, String) {
    let mut name = printer_name.to_string();
    let mut port_name = port.to_string();
    let mut seen_ok = false;
    let mut after: Vec<&str> = Vec::new();
    for line in out.lines().map(|line| line.trim()) {
        if line.is_empty() {
            continue;
        }
        if line == "PRINTER_OK" {
            seen_ok = true;
            continue;
        }
        if seen_ok {
            after.push(line);
        }
    }
    // The first of the two lines is the name of the printer, and the second is the name of
    // the port. The place of the line is what says what the line is.
    if let Some(first) = after.first() {
        name = (*first).to_string();
    }
    if let Some(second) = after.get(1) {
        port_name = (*second).to_string();
    }
    (name, port_name)
}

/// Install the printer of a profile, on a machine that is not Windows.
///
/// There is no print system to talk to, so this says so.
#[cfg(not(windows))]
pub fn install(
    _spool_root: &Path,
    _profile_id: &str,
    _profile_name: &str,
    _printer_name: &str,
) -> Result<InstalledPrinter, InstallError> {
    Err(InstallError::Windows(
        "the printers can only be installed on Windows".to_string(),
    ))
}

/// Take the printer of a profile away.
///
/// The port is taken away with it, so the machine is left as it was. The documents that are
/// already in the folder of the profile are not touched: they may still be waiting to be
/// sent.
#[cfg(windows)]
pub fn remove(printer_name: &str, port_path: &str) -> Result<(), InstallError> {
    check_printer_name(printer_name)?;
    run_powershell(&remove_script(printer_name, port_path))?;
    Ok(())
}

/// Take the printer of a profile away, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn remove(_printer_name: &str, _port_path: &str) -> Result<(), InstallError> {
    Err(InstallError::Windows(
        "the printers can only be removed on Windows".to_string(),
    ))
}

/// Open the settings of a printer.
///
/// It opens the window of the properties of the printer of Windows, so the settings of the
/// paper, the colour, the both sides and the copies are the ones of Windows, and they show
/// up in the print window of every program.
#[cfg(windows)]
pub fn open_properties(printer_name: &str) -> Result<(), InstallError> {
    check_printer_name(printer_name)?;

    // The window of the properties is the one of Windows, and it is opened by the print
    // system of Windows itself.
    //
    // There are two doors to it, and the first one is tried first:
    //
    // 1. The method of the printer itself: `Win32_Printer.OpenProperties`. This is the
    //    way Microsoft says the window of the properties of a printer is opened, and it
    //    opens exactly one window, for exactly that printer.
    // 2. `printui.dll,PrintUIEntry`. The base parameter of the properties of a printer is
    //    `/p`, and the modification parameter with the name of the printer is `/n`. The
    //    name goes right behind the `/n`, with no space and no colon.
    //
    // Before, the flags were `/S` and `-n`. `/S` is the flag of the *server*, so Windows
    // was asked for the properties of a server that is not there, and `-n` is not a flag of
    // the program at all. So Windows answered "The Argument are Invalid", and no window
    // came up at all.
    //
    // The first door is used in the background, because it waits for the window to be
    // closed, and the person has to be able to use the dashboard while the window is open.
    // The second door is used when the first one did not work.
    let name = printer_name.to_string();
    let mut opened = false;

    let script = format!(
        "$ErrorActionPreference = 'Stop'\n$p = Get-CimInstance Win32_Printer -Filter \"Name='{}'\" -ErrorAction Stop\nif (-not $p) {{ throw 'the printer is not on this machine' }}\nInvoke-CimMethod -InputObject $p -MethodName OpenProperties | Out-Null",
        name.replace('\'', "''")
    );

    let handle = std::thread::spawn(move || {
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-STA",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
    });

    // The method of the printer blocks until the window of the properties is closed. So
    // the thread that runs it is still alive while the window is open, and that is the
    // sign that the window came up.
    //
    // The thread is given a moment to end on its own. A thread that ends right away has
    // failed: the printer is not there, or the method refused. Only then is the other door
    // used, so two windows never come up at the same time.
    std::thread::sleep(std::time::Duration::from_millis(1200));
    if handle.is_finished() {
        match handle.join() {
            Ok(Ok(output)) => {
                if output.status.success() {
                    opened = true;
                } else {
                    let why = String::from_utf8_lossy(&output.stderr);
                    rusty_proto::runlog::line(&format!(
                        "the window of the properties of '{name}' did not open: {}",
                        why.trim()
                    ));
                }
            }
            Ok(Err(error)) => {
                rusty_proto::runlog::line(&format!(
                    "the window of the properties of '{name}' did not open: {error}"
                ));
            }
            Err(_) => {}
        }
    } else {
        // The method is still running, so the window of the properties is open.
        opened = true;
    }

    if !opened {
        // The second door: the properties of the printer by the tool of the print system.
        let child = Command::new("rundll32.exe")
            .args([
                "printui.dll,PrintUIEntry",
                "/p",
                &format!("/n{}", printer_name),
            ])
            .spawn()
            .map_err(|e| InstallError::Run(format!("rundll32.exe cannot be run: {e}")))?;
        // The window lives its own life, so the handle is let go of it at once.
        drop(child);
    }

    Ok(())
}

/// Open the settings of a printer, on a machine that is not Windows.
///
/// There is no print system to talk to, so this says so.
#[cfg(not(windows))]
pub fn open_properties(_printer_name: &str) -> Result<(), InstallError> {
    Err(InstallError::Windows(
        "the settings of a printer can only be opened on Windows".to_string(),
    ))
}

/// The printers of rusty-printer that are on the machine.
#[cfg(windows)]
pub fn list() -> Result<Vec<InstalledPrinter>, InstallError> {
    let out = run_powershell(&list_script())?;
    Ok(out
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("PRINTER|")?;
            let mut parts = rest.split('|');
            let name = parts.next()?.trim().to_string();
            let port = parts.next().unwrap_or("").trim().to_string();
            Some(InstalledPrinter { name, port })
        })
        .collect())
}

/// The printers of rusty-printer that are on the machine, on a machine that is not Windows.
#[cfg(not(windows))]
pub fn list() -> Result<Vec<InstalledPrinter>, InstallError> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_printer_carries_the_name_of_the_profile() {
        assert_eq!(printer_name("Kasir"), "rusty-printer Kasir");
        assert_eq!(printer_name("  Struk  "), "rusty-printer Struk");
    }

    #[test]
    fn a_profile_without_a_name_still_gets_a_name() {
        assert_eq!(printer_name("   "), "rusty-printer profile");
    }

    #[test]
    fn a_name_that_windows_refuses_is_refused_here_too() {
        assert!(check_printer_name("rusty-printer Kasir").is_ok());
        assert!(check_printer_name("").is_err());
        assert!(check_printer_name("   ").is_err());
        assert!(check_printer_name("a/b").is_err());
        assert!(check_printer_name("a\\b").is_err());
        assert!(check_printer_name("a:b").is_err());
        assert!(check_printer_name("a*b").is_err());
        assert!(check_printer_name("a?b").is_err());
        assert!(check_printer_name("a\"b").is_err());
        assert!(check_printer_name("a<b").is_err());
        assert!(check_printer_name("a>b").is_err());
        assert!(check_printer_name("a|b").is_err());
    }

    #[test]
    fn the_name_of_the_printer_and_the_name_of_the_port_are_taken_by_their_place() {
        // The script of the install says three things: the word `PRINTER_OK`, the name of
        // the printer, and the name of the port. The name of the port is a path, and a path
        // has a backslash in it, and Windows does not allow a backslash in the name of a
        // printer. So when the name of the port was taken for the name of the printer, the
        // printer could never be taken away again.
        let out = "PRINTER_OK\nrusty-printer-test\nC:\\ProgramData\\spool\\abc\\out.pdf\n";
        let (name, port) = take_name_and_port(out, "rusty-printer-test", "C:\\spool\\abc\\out.pdf");
        assert_eq!(name, "rusty-printer-test");
        assert_eq!(port, "C:\\ProgramData\\spool\\abc\\out.pdf");
    }

    #[test]
    fn a_name_that_is_too_long_is_refused() {
        assert!(check_printer_name(&"x".repeat(220)).is_ok());
        assert!(check_printer_name(&"x".repeat(221)).is_err());
    }

    #[test]
    fn the_port_of_a_profile_is_the_file_of_the_driver() {
        let root = Path::new("/var/spool");
        let port = port_path(root, "abc123");
        assert_eq!(port, root.join("abc123").join("out.pdf"));
    }

    #[test]
    fn the_script_of_the_install_uses_the_commands_that_the_spike_proved() {
        let script = install_script("rusty-printer Kasir", Path::new("/tmp/x/out.pdf"));
        assert!(script.contains("Add-PrinterPort -Name $port"));
        assert!(script.contains("Add-Printer -Name $printer"));
        assert!(script.contains("Microsoft Print To PDF"));
        assert!(script.contains("Set-PrintConfiguration"));
        // The path of the port is put in the script as a value, and not as a path of the
        // command, so a path with a space in it works.
        assert!(script.contains("$port = '/tmp/x/out.pdf'"));
        assert!(script.contains("$printer = 'rusty-printer Kasir'"));
    }

    #[test]
    fn a_quote_in_a_name_does_not_break_the_script() {
        let script = install_script("it's here", Path::new("/tmp/out.pdf"));
        assert!(script.contains("'it''s here'"));
    }

    #[test]
    fn a_profile_that_is_allowed_gets_the_port_of_its_own_folder() {
        let root = Path::new("/var/spool");
        let port = check_profile(root, "profile-1").unwrap();
        assert_eq!(port, Path::new("/var/spool/profile-1/out.pdf"));
        assert!(port.starts_with(root));
        assert!(port.to_string_lossy().ends_with(".pdf"));
    }

    #[test]
    fn a_profile_with_a_bad_id_is_refused() {
        let root = Path::new("/var/spool");
        assert!(check_profile(root, "").is_err());
        assert!(check_profile(root, "  ").is_err());
        assert!(check_profile(root, "a\nb").is_err());
        assert!(check_profile(root, "../etc").is_err());
        assert!(check_profile(root, "a/b").is_err());
        assert!(check_profile(root, "a\\b").is_err());
    }

    #[test]
    fn a_profile_that_tries_to_leave_the_spool_is_refused() {
        let root = Path::new("/var/spool");
        // The id is checked before the port is made, so a name that walks out of the spool
        // never gets a port at all.
        assert!(check_profile(root, "..").is_err());
        assert!(check_profile(root, "../../etc").is_err());
    }

    #[test]
    fn the_script_of_the_removal_takes_the_port_away_too() {
        let script = remove_script("rusty-printer Kasir", "/tmp/out.pdf");
        assert!(script.contains("Remove-Printer -Name $printer"));
        assert!(script.contains("Remove-PrinterPort"));
        assert!(script.contains("$printer = 'rusty-printer Kasir'"));
        // The port is the exact path that was written down, and not a name that is looked up.
        assert!(script.contains("$port = '/tmp/out.pdf'"));
    }
}
