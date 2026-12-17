<#
.SYNOPSIS
    Installs one rusty-printer Plan C printer: a file port plus the "Microsoft Print To PDF" driver.

.DESCRIPTION
    One printer per profile. The port name should be a FILE PATH, so the driver writes the PDF
    straight to that path instead of opening the "Save Print Output As" dialog.

    That "should" is exactly what the spike is here to find out, so this script tries the
    plausible forms of a file port and reports which one Windows accepted:

      A. the full path of the file   -> "...\kasir\out.pdf"
      B. the folder                  -> "...\kasir"
      C. PORTPROMPT:                 -> the driver asks the user where to save (the fallback)

    The paper, the orientation and the colour are set on the printer, and copies is forced to 1,
    because a driver that writes two copies to one path overwrites the file and loses the
    document. The server makes the copies.

.EXAMPLE
    .\install-fileport-printer.ps1 -ProfileId kasir -PrinterName "rusty-printer Kasir" -PaperSize A4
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
    $all = @(Get-PrinterDriver -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    Say "the driver '$DriverName' is NOT installed."
    Say "the drivers on this machine ($($all.Count)): $($all -join ', ')"
    throw "the driver '$DriverName' is missing. Install 'Microsoft Print To PDF' (the Print-to-PDF optional feature) first."
}
Say "the driver is there: $($driver.Name)"

# --- the folder of this profile --------------------------------------------
$profileDir = Join-Path $SpoolRoot $ProfileId
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
$portPath = Join-Path $profileDir "out.pdf"
Say "the wanted file port is: $portPath"

# --- remove an old printer with the same name -------------------------------
$old = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
if ($old) {
    Say "a printer named '$PrinterName' already exists, removing it"
    Remove-Printer -Name $PrinterName -ErrorAction Stop
}

# --- try the forms of a file port ------------------------------------------
# The file path first. If Windows refuses it, the folder. If that is refused too,
# PORTPROMPT: as the fallback, so the printer exists and the spike can still tell
# that the driver asks the user for a file name.
$candidates = @(
    @{ kind = "A: the full path of the file"; name = $portPath },
    @{ kind = "B: the folder";              name = $profileDir },
    @{ kind = "C: PORTPROMPT: (the fallback)"; name = "PORTPROMPT:" }
)

$chosen = $null
foreach ($c in $candidates) {
    Say "trying the port $($c.kind): '$($c.name)'"
    try {
        # a port of this name may already exist from an earlier run
        $existing = Get-PrinterPort -Name $c.name -ErrorAction SilentlyContinue
        if ($existing) {
            Say "  the port already exists, removing it first"
            Remove-PrinterPort -Name $c.name -ErrorAction SilentlyContinue
        }
        Add-PrinterPort -Name $c.name -ErrorAction Stop
        $check = Get-PrinterPort -Name $c.name -ErrorAction SilentlyContinue
        if ($check) {
            Say "  ACCEPTED. it reads back as: Name='$($check.Name)' host='$($check.PrinterHostAddress)' number='$($check.PortNumber)' protocol='$($check.Protocol)'"
            $chosen = $c
            break
        } else {
            Say "  Add-PrinterPort said nothing and the port is not there"
        }
    } catch {
        Say "  REFUSED: $($_.Exception.Message)"
    }
}

if (-not $chosen) {
    throw "no form of a file port was accepted. The report above says which ones were tried."
}
$portName = $chosen.name
Say "the port that will be used: '$portName' ($($chosen.kind))"

# --- the printer ------------------------------------------------------------
try {
    Add-Printer -Name $PrinterName -DriverName $DriverName -PortName $portName -ErrorAction Stop
    Say "the printer was created"
} catch {
    Say "Add-Printer failed: $($_.Exception.Message)"
    Say "the port stays, so the next try can reuse it"
    throw
}

$printer = Get-Printer -Name $PrinterName
Say "the printer reads back as: Name='$($printer.Name)' Driver='$($printer.DriverName)' Port='$($printer.PortName)' Type='$($printer.Type)'"
Say "shared=$($printer.Shared)  published=$($printer.Published)  status=$($printer.PrinterStatus)"

# --- the settings of the printer --------------------------------------------
# The paper, the orientation and the colour have to match the server printer.
# The copies are forced to 1; the server makes them.
#
# Two ways to set them, because the machine may have either:
#   - Set-PrintConfiguration, which is the modern way (PowerShell 6 and later)
#   - System.Drawing.Printing.PrinterSettings, which works on PowerShell 5.1
# The first one that works wins, and the result is read back either way.
$paperSizeName = switch ($PaperSize) {
    "A4"     { "A4" }
    "Letter" { "Letter" }
    "Legal"  { "Legal" }
    "A5"     { "A5" }
}
$colorName = if ($ColorMode -eq "monochrome") { "GrayScale" } else { "Color" }

$settingsSet = $false

if (Get-Command Set-PrintConfiguration -ErrorAction SilentlyContinue) {
    Say "using Set-PrintConfiguration (PowerShell $([int]$PSVersionTable.PSVersion.Major).$( [int]$PSVersionTable.PSVersion.Minor))"
    try {
        $cfg = Get-PrintConfiguration -PrinterName $PrinterName -ErrorAction Stop
        $cfg.Collator = $null
        Set-PrintConfiguration -PrinterName $PrinterName -PaperSize $paperSizeName `
            -Color $colorName -ErrorAction Stop
        Say "the settings were written: paper=$paperSizeName color=$colorName"
        $settingsSet = $true
    } catch {
        Say "Set-PrintConfiguration failed: $($_.Exception.Message)"
    }
}

if (-not $settingsSet) {
    Say "using System.Drawing.Printing.PrinterSettings"
    try {
        Add-Type -AssemblyName System.Drawing -ErrorAction Stop
    } catch {
        Say "the assembly System.Drawing could not be loaded: $($_.Exception.Message)"
    }
    try {
        $ps = New-Object System.Drawing.Printing.PrinterSettings
        $ps.PrinterName = $PrinterName
        if (-not $ps.PrinterValid) {
            Say "the printer '$PrinterName' is not valid for PrinterSettings"
        } else {
            # the paper sizes the driver offers, so we pick the right one by name
            $paper = $ps.PaperSizes | Where-Object { $_.PaperName -eq $paperSizeName } | Select-Object -First 1
            if ($paper) {
                $ps.PaperSize = $paper
                Say "the paper '$paperSizeName' was found in the driver (kind $($paper.Kind))"
            } else {
                Say "the driver does not offer the paper '$paperSizeName'. it offers: $(($ps.PaperSizes | ForEach-Object { $_.PaperName }) -join ', ')"
            }
            if ($Orientation -eq "landscape") {
                $ps.Orientation = [System.Drawing.Printing.Orientation]::Landscape
            } else {
                $ps.Orientation = [System.Drawing.Printing.Orientation]::Portrait
            }
            if ($ColorMode -eq "monochrome") {
                $ps.Color = [System.Drawing.Printing.ColorMode]::BlackAndWhite
            } else {
                $ps.Color = [System.Drawing.Printing.ColorMode]::Color
            }
            $ps.Copies = 1
            $ps.Save()
            Say "the settings were written: paper=$paperSizeName orientation=$Orientation color=$ColorMode copies=1"
            $settingsSet = $true
        }
    } catch {
        Say "the settings could not be written: $($_.Exception.Message)"
        Say "the printer is installed, but its settings are the defaults. Say so in the report."
    }
}

# --- read the settings back -------------------------------------------------
try {
    Add-Type -AssemblyName System.Drawing -ErrorAction SilentlyContinue
    $back = New-Object System.Drawing.Printing.PrinterSettings
    $back.PrinterName = $PrinterName
    if ($back.PrinterValid) {
        Say "the settings read back: paper='$($back.PaperSize.PaperName)' orientation=$($back.Orientation) color=$($back.Color) copies=$($back.Copies) duplex=$($back.Duplex)"
    } else {
        Say "the settings could not be read back for '$PrinterName'"
    }
} catch {
    Say "reading the settings back failed: $($_.Exception.Message)"
}

Say "=== done ==="
$log -join "`n" | Set-Content -Path (Join-Path $profileDir "install.log") -Encoding UTF8
