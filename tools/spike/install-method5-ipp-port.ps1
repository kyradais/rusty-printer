<#
.SYNOPSIS
    S02 spike: install the loopback printer with an IPP port (the Internet Port).

.DESCRIPTION
    The earlier methods failed for a known reason:
    `Add-Printer -ConnectionName` only takes a UNC share name, never a URL, and
    `Add-PrinterPort` has no IPP parameter, so it made a Standard TCP/IP port in
    RAW mode. RAW speaks raw bytes on the socket while the listener speaks HTTP,
    so the Windows spooler never got through.

    This method creates the port the way the printer wizard does: the full URL
    is the port name and the monitor is "Internet Port" (ippmon.dll), which is
    the component that speaks IPP over HTTP.

    Three tries, in this order:
      1. `Add-Printer -IppURL` — the modern way, Windows picks the driver.
      2. The port through CIM, then `Add-Printer` with that port.
      3. The port through CIM with "Internet Port", then `Add-Printer` with the
         IPP class driver.

    Run this in an elevated PowerShell.

.EXAMPLE
    .\install-method5-ipp-port.ps1
    .\install-method5-ipp-port.ps1 -Port 47633 -PrinterName "rusty-printer spike5"
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [string]$PrinterName = "rusty-printer spike5",
    [string]$DriverName = "Microsoft IPP Class Driver",
    [string]$Path = "/ipp/print"
)

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

# The port of an IPP printer is the url of the printer. The IPP port monitor
# takes both schemes, and the printer asks for the url in the answer, so both
# are tried.
$urls = @(
    "ipp://127.0.0.1:$Port$Path",
    "http://127.0.0.1:$Port$Path"
)
$url = $urls[0]

Write-Section "environment"
Write-Output "os:          $([System.Environment]::OSVersion.VersionString)"
Write-Output "is admin:    $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Write-Output "printer:     $PrinterName"
Write-Output "driver:      $DriverName"
Write-Output "urls:        $($urls -join ', ')"

Write-Section "is the Internet Printing Client there"
# ippmon.dll is the port monitor that speaks IPP. Without it no IPP port can
# exist, so this check decides whether the rest is worth trying.
$ippmon = Join-Path $env:windir "System32\ippmon.dll"
if (Test-Path $ippmon) {
    Write-Output "ippmon.dll:  found at $ippmon"
} else {
    Write-Output "ippmon.dll:  MISSING - the Internet Printing Client is not in working order"
    Write-Output "             the feature said it was enabled while the file was not on the disk,"
    Write-Output "             which is a broken payload. Repair it with:"
    Write-Output "             .\repair-printing-components.ps1"
    Write-Output "             or by hand:"
    Write-Output "             DISM /Online /Enable-Feature /FeatureName:Printing-Foundation-InternetPrinting-Client /All"
    Write-Output "             Without that file the Microsoft IPP Class Driver cannot send a job:"
    Write-Output "             it has no IPP port monitor to send through."
    Write-Output "             The rest of this method is skipped."
    exit 1
}

Write-Section "removing an older printer with the same name"
$old = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
if ($old) {
    Write-Output "removing it"
    Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue
} else {
    Write-Output "no printer with that name yet"
}

$installed = $false

# ------------------------------------------- try 1: Add-Printer with the url
Write-Section "try 1: Add-Printer with the url as the port name"
# The port of an IPP printer is the url of the printer. Windows makes the
# port itself when the port name is a url, and the monitor of that port is
# the IPP port monitor (ippmon.dll). Both schemes are tried, because the
# printer asks for the url in the answer and the two do not match.
foreach ($oneUrl in $urls) {
    Write-Output "trying the port name '$oneUrl'"
    try {
        Add-Printer -Name $PrinterName -PortName $oneUrl -DriverName $DriverName -ErrorAction Stop
        Write-Output "RESULT: OK"
        $url = $oneUrl
        $installed = $true
        break
    } catch {
        Write-Output "RESULT: FAILED"
        Write-Output "  message: $($_.Exception.Message)"
    }
}

# ------------------------------------------------- try 2 and 3: the port by CIM
if (-not $installed) {
    Write-Section "try 2 and 3: the Internet Port through CIM"
    Write-Output "the port name is the full url and the monitor is 'Internet Port'"

    $existing = Get-PrinterPort -Name $url -ErrorAction SilentlyContinue
    if ($existing) {
        Write-Output "removing the older port"
        Remove-PrinterPort -Name $url -ErrorAction SilentlyContinue
    }

    $portCreated = $false
    try {
        # The full url is the name of the port, and the monitor "Internet Port"
        # is the one that speaks IPP over HTTP.
        $portClass = Get-CimClass -Namespace ROOT/StandardCimv2 -ClassName MSFT_PrinterPort
        New-CimInstance -CimClass $portClass -Property @{
            Name        = $url
            PortMonitor = "Internet Port"
        } -ErrorAction Stop | Out-Null
        Write-Output "RESULT: the port was created"

        # The port must really be there, otherwise the printer would fall back
        # to some other port.
        $check = Get-PrinterPort -Name $url -ErrorAction SilentlyContinue
        if (-not $check) {
            Write-Output "RESULT: the port is not there after it was created"
        } else {
            Write-Output "the monitor of the port: '$($check.PortMonitor)'"
            $portCreated = $true
        }
    } catch {
        Write-Output "RESULT: the port could not be created"
        Write-Output "  message: $($_.Exception.Message)"
    }

    if ($portCreated) {
        try {
            Add-Printer -Name $PrinterName -PortName $url -DriverName $DriverName -ErrorAction Stop
            Write-Output "RESULT: OK - the printer was created"
            $installed = $true
        } catch {
            Write-Output "RESULT: FAILED to create the printer"
            Write-Output "  message: $($_.Exception.Message)"
        }
    }
}

# ------------------------------------------- try 4: Add-Printer -IppURL
if (-not $installed) {
    Write-Section "try 4: Add-Printer -IppURL"
    # The parameter does not exist in every PowerShell version, so it is looked
    # up first. The name of the printer is given here too, because the
    # parameter needs it.
    $hasIppUrl = (Get-Command Add-Printer).Parameters.ContainsKey("IppURL")
    if (-not $hasIppUrl) {
        Write-Output "RESULT: this PowerShell has no -IppURL parameter, so it is skipped"
    } else {
        try {
            Add-Printer -IppURL $url -Name $PrinterName -ErrorAction Stop
            Write-Output "RESULT: OK"
            $installed = $true
        } catch {
            Write-Output "RESULT: FAILED"
            Write-Output "  message: $($_.Exception.Message)"
        }
    }
}

# ----------------------------------------------------------------- the verdict
Write-Section "the printer and its port now"
$printer = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
if ($printer) {
    Write-Output "printer:  $($printer.Name)"
    Write-Output "driver:   $($printer.DriverName)"
    Write-Output "port:     $($printer.PortName)"
    Write-Output "status:   $($printer.PrinterStatus)"
} else {
    Write-Output "no printer with that name"
}

$port = Get-PrinterPort -Name $url -ErrorAction SilentlyContinue
if ($port) {
    Write-Output "port monitor: $($port.PortMonitor)"
    Write-Output "port protocol: $($port.Protocol)"
    if ($port.PortMonitor -eq "Internet Port") {
        Write-Output "GOOD: this is a real IPP port, the spooler will speak HTTP to it"
    } else {
        Write-Output "BAD: this is not an IPP port, the spooler will not reach the listener"
    }
} else {
    Write-Output "no port with the url as its name"
}

Write-Section "the printers now on this machine"
Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName, PrinterStatus |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "the ports now on this machine"
Get-PrinterPort -ErrorAction SilentlyContinue |
    Select-Object Name, PortMonitor, PrinterHostAddress, PortNumber, Protocol |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "next"
if ($installed) {
    Write-Output "Print a page to '$PrinterName' and watch the spike log."
    Write-Output "If nothing arrives, run install-method3-printui.ps1 as well."
} else {
    Write-Output "This method did not work. Run install-method3-printui.ps1 next."
}
