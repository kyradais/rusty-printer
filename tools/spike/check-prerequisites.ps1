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
foreach ($feature in @("Printing-Foundation-Features", "Printing-PrintToPDFServices-Features", "Printing-InternetPrintingClient-Features")) {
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

Write-Section "the spooler"
$spooler = Get-Service -Name Spooler -ErrorAction SilentlyContinue
if ($spooler) {
    Write-Output "  Spooler: $($spooler.Status)"
} else {
    Write-Output "  the Spooler service is not there"
}

Write-Section "is the loopback port $Port free?"
$inUse = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
if ($inUse) {
    Write-Output "  IN USE by:"
    $inUse | ForEach-Object { Write-Output "    pid $($_.OwningProcess)" }
    Write-Output "  stop the spike before installing the printer"
} else {
    Write-Output "  free"
}

Write-Section "next"
Write-Output "Start the spike on this machine first, then run install-method1-add-printer.ps1."
