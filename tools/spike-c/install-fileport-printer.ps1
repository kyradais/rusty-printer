<#
.SYNOPSIS
    Installs one rusty-printer Plan C printer: a file port plus the "Microsoft Print To PDF" driver.

.DESCRIPTION
    One printer per profile. The port name is a FILE PATH, not a url and not a UNC share:
    that is what makes the driver write the PDF straight to that path instead of opening
    the "Save Print Output As" dialog.

    The DEVMODE of the printer is locked to the profile capabilities, and copies is forced
    to 1, because a driver that writes two copies to one path overwrites the file and
    loses the document. The server makes the copies.

.EXAMPLE
    .\install-fileport-printer.ps1 -ProfileId kasir -PrinterName "rusty-printer Kasir" -PaperSize A4 -Orientation portrait -ColorMode color
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ProfileId,
    [string]$PrinterName = "rusty-printer $ProfileId",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [string]$DriverName = "Microsoft Print To PDF",
    [ValidateSet("A4", "Letter", "Legal", "A5")][string]$PaperSize = "A4",
    [ValidateSet("portrait", "landscape")][string]$Orientation = "portrait",
    [ValidateSet("color", "monochrome")][string]$ColorMode = "color"
)

$ErrorActionPreference = 'Stop'
$log = [System.Collections.Generic.List[string]]::new()
function Say([string]$m) { $log.Add($m); Write-Host $m }

Say "=== install the Plan C printer for profile '$ProfileId' ==="
Say "printer name : $PrinterName"
Say "spool root   : $SpoolRoot"

# --- the driver must exist -------------------------------------------------
$driver = Get-PrinterDriver -Name $DriverName -ErrorAction SilentlyContinue
if (-not $driver) {
    $all = Get-PrinterDriver | Select-Object -ExpandProperty Name
    Say "the driver '$DriverName' is NOT installed."
    Say "the drivers on this machine: $($all -join ', ')"
    throw "the driver '$DriverName' is missing. Install 'Microsoft Print To PDF' (Print-to-PDF feature) first."
}
Say "the driver is there: $($driver.Name)"

# --- the folder of this profile --------------------------------------------
$profileDir = Join-Path $SpoolRoot $ProfileId
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
$portPath = Join-Path $profileDir "out.pdf"
Say "the file port is: $portPath"

# --- remove an old printer with the same name -------------------------------
$old = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
if ($old) {
    Say "a printer named '$PrinterName' already exists, removing it"
    Remove-Printer -Name $PrinterName -ErrorAction Stop
}
$oldPort = Get-PrinterPort -Name $portPath -ErrorAction SilentlyContinue
if ($oldPort) {
    Say "the file port already exists, removing it"
    Remove-PrinterPort -Name $portPath -ErrorAction Stop
}

# --- the file port ----------------------------------------------------------
# The port name is the path. A local port, no host, no number.
try {
    Add-PrinterPort -Name $portPath -ErrorAction Stop
    Say "the file port was created"
} catch {
    Say "Add-PrinterPort failed: $($_.Exception.Message)"
    throw
}

$check = Get-PrinterPort -Name $portPath -ErrorAction SilentlyContinue
if (-not $check) {
    throw "the file port '$portPath' does not exist after Add-PrinterPort, so the driver cannot write to it."
}
Say "the port reads back as: Name='$($check.Name)' PrinterHostAddress='$($check.PrinterHostAddress)' PortNumber='$($check.PortNumber)'"

# --- the printer ------------------------------------------------------------
try {
    Add-Printer -Name $PrinterName -DriverName $DriverName -PortName $portPath -ErrorAction Stop
    Say "the printer was created"
} catch {
    Say "Add-Printer failed: $($_.Exception.Message)"
    Remove-PrinterPort -Name $portPath -ErrorAction SilentlyContinue
    throw
}

$printer = Get-Printer -Name $PrinterName
Say "the printer reads back as: Name='$($printer.Name)' Driver='$($printer.DriverName)' Port='$($printer.PortName)' Type='$($printer.Type)'"
Say "shared=$($printer.Shared)  published=$($printer.Published)"

# --- lock the DEVMODE -------------------------------------------------------
# The paper, the orientation and the colour have to match the server printer.
# The copies are forced to 1; the server makes them.
$paperMap = @{ "A4" = 9; "Letter" = 1; "Legal" = 5; "A5" = 11 }
$devmode = New-Object System.Drawing.Printing.PrinterSettings
$devmode.PaperSize = $paperMap[$PaperSize]
$devmode.Orientation = if ($Orientation -eq "landscape") { [System.Drawing.Printing.Orientation]::Landscape } else { [System.Drawing.Printing.Orientation]::Portrait }
$devmode.Color = if ($ColorMode -eq "monochrome") { [System.Drawing.Printing.ColorMode]::BlackAndWhite } else { [System.Drawing.Printing.ColorMode]::Color }
$devmode.Copies = 1

try {
    $devmode.Save()
    Say "the DEVMODE was written: paper=$PaperSize orientation=$Orientation color=$ColorMode copies=1"
} catch {
    Say "writing the DEVMODE failed: $($_.Exception.Message)"
    Say "the printer is installed, but its settings are the defaults. Say so in the report."
}

# --- read the DEVMODE back -------------------------------------------------
try {
    $back = New-Object System.Drawing.Printing.PrinterSettings
    $back.PrinterName = $PrinterName
    if ($back.PrinterValid) {
        Say "the DEVMODE reads back: paper=$($back.PaperSize.PaperSize) ($($back.PaperSize.PaperName)) orientation=$($back.Orientation) color=$($back.Color) copies=$($back.Copies) duplex=$($back.Duplex)"
    } else {
        Say "the DEVMODE could not be read back for '$PrinterName'"
    }
} catch {
    Say "reading the DEVMODE back failed: $($_.Exception.Message)"
}

Say "=== done ==="
$log -join "`n" | Set-Content -Path (Join-Path $profileDir "install.log") -Encoding UTF8
