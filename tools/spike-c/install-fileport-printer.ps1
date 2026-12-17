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
$logPath = Join-Path $env:TEMP "rusty-s02b-install.log"
function Say([string]$m) {
    $log.Add($m)
    # Write-Output, so the caller can capture it through the pipeline. Write-Host does not
    # go to the success stream, so the caller would see nothing at all.
    Write-Output $m
    try { Add-Content -LiteralPath $script:logPath -Value $m -Encoding UTF8 } catch { }
}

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

# --- find a port by name ---------------------------------------------------
# Get-PrinterPort -Name is not reliable for the ports we make: the name is a path with
# backslashes, and the lookup comes back empty even though the port is really there.
# So the ports are listed and the name is compared in the script.
function Get-PortByName([string]$Name) {
    try {
        $all = @(Get-PrinterPort -ErrorAction SilentlyContinue)
        foreach ($p in $all) {
            if ($p.Name -eq $Name) { return $p }
        }
    } catch { }
    return $null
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

    # a port of this name may already exist from an earlier run
    $existing = Get-PortByName $c.name
    if ($existing) {
        Say "  the port already exists"
        if ($c.kind -like "C:*") {
            # PORTPROMPT: is in use by the printers that come with Windows. It must not
            # be removed, or those printers break.
            Say "  it is kept, because the printers of Windows use it"
        } else {
            try {
                Remove-PrinterPort -Name $c.name -ErrorAction Stop
                Say "  it was removed, so it can be made again"
            } catch {
                Say "  it could not be removed: $($_.Exception.Message). it is used anyway."
            }
        }
    }

    try {
        Add-PrinterPort -Name $c.name -ErrorAction Stop
        Say "  Add-PrinterPort did not throw"
    } catch {
        Say "  REFUSED: $($_.Exception.Message)"
        continue
    }

    $check = Get-PortByName $c.name
    if ($check) {
        Say "  ACCEPTED. it reads back as: Name='$($check.Name)' host='$($check.PrinterHostAddress)' number='$($check.PortNumber)' protocol='$($check.Protocol)'"
        $chosen = $c
        break
    }

    # Add-PrinterPort did not throw, but the port is not in the list. Sometimes the port
    # takes a moment to appear, so it is looked for once more.
    Start-Sleep -Milliseconds 700
    $check = Get-PortByName $c.name
    if ($check) {
        Say "  ACCEPTED (after a short wait). it reads back as: Name='$($check.Name)' host='$($check.PrinterHostAddress)' number='$($check.PortNumber)' protocol='$($check.Protocol)'"
        $chosen = $c
        break
    }

    Say "  Add-PrinterPort did not throw, but the port is not in the list of the ports"
}

if (-not $chosen) {
    Say "the ports that exist on this machine:"
    try {
        Get-PrinterPort -ErrorAction SilentlyContinue | ForEach-Object { Say "  '$($_.Name)'" }
    } catch { Say "  the port list could not be read: $($_.Exception.Message)" }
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
$paperSizeName = $PaperSize
$colorName = if ($ColorMode -eq "monochrome") { "monochrome" } else { "color" }

# The DEVMODE is written through the DocumentProperties call of winspool.drv. That call
# works on every Windows, whatever the version of PowerShell is, and it changes only the
# settings that are asked for. The old Set-PrintConfiguration and System.Drawing ways are
# tried after it, because the spike wants to know what works.
$settingsSet = $false

# Set-PrintConfiguration is the primary way, because it worked on this machine and it has
# a read-back of its own that reports the settings as first class properties. The DEVMODE
# call is only the fallback, because it can write a DEVMODE that the driver then ignores,
# and worse, one that is empty.
Say "trying Set-PrintConfiguration"
try {
    # On the PowerShell 5.1 of Windows 10 the -Color of this cmdlet is a BOOLEAN, not a
    # name like GrayScale. So the boolean form is tried first and the name form after it.
    $colorSwitch = @(
        @{ name = "the boolean form"; value = ($colorName -ne "monochrome") },
        @{ name = "the name form";     value = $(if ($colorName -eq "monochrome") { "GrayScale" } else { "Color" }) }
    )
    foreach ($cs in $colorSwitch) {
        try {
            Set-PrintConfiguration -PrinterName $PrinterName -PaperSize $paperSizeName `
                -Color $cs.value -ErrorAction Stop
            Say "the settings were written with Set-PrintConfiguration ($($cs.name))"
            $settingsSet = $true
            break
        } catch {
            Say "  Set-PrintConfiguration with $($cs.name) failed: $($_.Exception.Message)"
        }
    }
} catch {
    Say "Set-PrintConfiguration failed: $($_.Exception.Message)"
}

if (-not $settingsSet) {
    Say "trying the DEVMODE through DocumentProperties"
    try {
        . (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "devmode.ps1")
        Set-PrinterDevMode -PrinterName $PrinterName -PaperSize $paperSizeName `
            -Orientation $Orientation -ColorMode $colorName -Copies 1
        Say "the DEVMODE was written with DocumentProperties: paper=$paperSizeName orientation=$Orientation color=$colorName copies=1"
        $settingsSet = $true
    } catch {
        Say "the DEVMODE could not be written with DocumentProperties: $($_.Exception.Message)"
    }
}

if (-not $settingsSet) {
    Say "trying System.Drawing.Printing.PrinterSettings"
    try {
        Add-Type -AssemblyName System.Drawing -ErrorAction Stop
        $ps = New-Object System.Drawing.Printing.PrinterSettings
        $ps.PrinterName = $PrinterName
        if (-not $ps.PrinterValid) {
            Say "the printer '$PrinterName' is not valid for PrinterSettings"
        } else {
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
            Say "the settings were written with PrinterSettings"
            $settingsSet = $true
        }
    } catch {
        Say "the settings could not be written with PrinterSettings: $($_.Exception.Message)"
        Say "the printer is installed, but its settings are the defaults. Say so in the report."
    }
}

# --- read the settings back -------------------------------------------------
# The read-back has to be a read-back of the same way the settings were written, otherwise
# it proves nothing. So Get-PrintConfiguration is the first one to ask.
try {
    $back = Get-PrintConfiguration -PrinterName $PrinterName -ErrorAction Stop
    Say "the settings read back: paper='$($back.PaperSize)' color=$($back.Color) duplex=$($back.Duplex) orientation=$($back.Orientation) copies=$($back.Copies)"
    Say "the driver offers the papers: $((Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue).PrinterPaperSizes -join ', ')"
} catch {
    Say "reading the settings back with Get-PrintConfiguration failed: $($_.Exception.Message)"
}

try {
    . (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "devmode.ps1")
    $dm = Get-PrinterDevMode -PrinterName $PrinterName
    Say "the DEVMODE reads back: paper='$($dm.PaperName)' (number $($dm.PaperSize)) form='$($dm.FormName)' orientation=$($dm.Orientation) copies=$($dm.Copies) color=$($dm.Color) duplex=$($dm.Duplex)"
    if ($dm.Fields -eq 0 -and $dm.Copies -eq 0 -and $dm.Orientation -eq 0) {
        Say "the DEVMODE is all zeroes, so the driver gave nothing. The real settings are the ones of Get-PrintConfiguration above."
    }
} catch {
    Say "reading the DEVMODE back failed: $($_.Exception.Message)"
}

Say "=== done ==="
$log -join "`n" | Set-Content -Path (Join-Path $profileDir "install.log") -Encoding UTF8
