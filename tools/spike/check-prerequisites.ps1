<#
.SYNOPSIS
    S02 spike: check what the machine offers before installing anything.

.DESCRIPTION
    Prints the state of the printing stack, so the S02 results can be read
    without guessing:

    - the optional Windows features that the IPP path needs
    - the IPP class driver
    - the printers and the ports
    - the spooler service
    - whether the loopback port 47633 is free

    Run this in an elevated PowerShell.

.EXAMPLE
    .\check-prerequisites.ps1
    .\check-prerequisites.ps1 -Port 47633
#>
[CmdletBinding()]
param(
    [int]$Port = 47633
)

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

Write-Section "machine"
Write-Output "os:           $([System.Environment]::OSVersion.VersionString)"
Write-Output "build:        $((Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion").CurrentBuild)"
Write-Output "name:         $env:COMPUTERNAME"
Write-Output "is admin:     $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Write-Output "date:         $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"

Write-Section "the optional features that matter"
foreach ($feature in @("Printing-Foundation-Features", "Printing-PrintToPDFServices-Features", "Printing-Foundation-InternetPrinting-Client")) {
    $state = Get-WindowsOptionalFeature -Online -FeatureName $feature -ErrorAction SilentlyContinue
    if ($state) {
        Write-Output ("  {0,-45} {1}" -f $feature, $state.State)
    } else {
        Write-Output ("  {0,-45} <unknown>" -f $feature)
    }
}
Write-Output "  (the 'Internet Printing Client' feature is what Add-Printer -ConnectionName needs on Windows 10)"

Write-Section "the printers"
Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName, PrinterStatus |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "the IPP drivers"
$drivers = Get-PrinterDriver -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "*IPP*" }
if ($drivers) {
    $drivers | ForEach-Object { Write-Output "  $($_.Name)" }
} else {
    Write-Output "  none found"
}

Write-Section "the ports"
Get-PrinterPort -ErrorAction SilentlyContinue |
    Select-Object Name, PrinterHostAddress, PortNumber, Protocol |
    Format-Table -AutoSize | Out-String | Write-Output

# The channel of the print service is off by default on Windows 10, and then
# the log says nothing about a job that was thrown away. Turning it on costs
# nothing and gives the next run the reason of a failure.
$channel = "Microsoft-Windows-PrintService/Operational"
$channelState = (Get-WinEvent -ListLog $channel -ErrorAction SilentlyContinue).IsEnabled
if ($channelState -ne $true) {
    Write-Output "turning the print service log on"
    wevtutil sl $channel /e:true | Out-Null
    $channelState = (Get-WinEvent -ListLog $channel -ErrorAction SilentlyContinue).IsEnabled
}
Write-Output "the print service log is on: $channelState"

Write-Section "the spooler"
$spooler = Get-Service -Name Spooler -ErrorAction SilentlyContinue
if ($spooler) {
    Write-Output "  Spooler: $($spooler.Status)"
} else {
    Write-Output "  the Spooler service is not there"
}

Write-Section "is the loopback port $Port in use?"
$inUse = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
if ($inUse) {
    Write-Output "  IN USE by:"
    $inUse | ForEach-Object { Write-Output "    pid $($_.OwningProcess)" }
    $spike = Get-Process -Id $inUse[0].OwningProcess -ErrorAction SilentlyContinue
    if ($spike -and $spike.ProcessName -eq "spike") {
        Write-Output "  that is the spike - good, the listener is running"
    } else {
        Write-Output "  that is NOT the spike - another program uses this port"
        Write-Output "  stop it, or start the spike on another port"
    }
} else {
    Write-Output "  free - the spike is not running yet"
}

Write-Section "next"
Write-Output "The spike must be running in another window while the printer is installed."
Write-Output "Then run install-method1-add-printer.ps1."
