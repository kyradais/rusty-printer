<#
.SYNOPSIS
    S02 spike: remove the printers that the spike installed.

.DESCRIPTION
    Removes every printer and every port whose name starts with "rusty-spike"
    or "rusty-printer spike", so the machine is clean after the spike.

    Run this in an elevated PowerShell.

.EXAMPLE
    .\cleanup-printers.ps1
#>
[CmdletBinding()]
param(
    [string]$NamePrefix = "rusty-spike"
)

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

Write-Section "the printers to remove"
$printers = Get-Printer -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "$NamePrefix*" -or $_.Name -like "rusty-printer spike*" }
if (-not $printers) {
    Write-Output "  none"
} else {
    $printers | ForEach-Object { Write-Output "  $($_.Name) (port $($_.PortName))" }
}

Write-Section "removing them"
foreach ($printer in $printers) {
    Write-Output "  removing $($printer.Name)"
    Remove-Printer -Name $printer.Name -ErrorAction SilentlyContinue
}

Write-Section "the ports to remove"
$ports = Get-PrinterPort -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "$NamePrefix*" }
if (-not $ports) {
    Write-Output "  none"
} else {
    $ports | ForEach-Object { Write-Output "  $($_.Name)" }
}

Write-Section "removing them"
foreach ($port in $ports) {
    Write-Output "  removing $($port.Name)"
    Remove-PrinterPort -Name $port.Name -ErrorAction SilentlyContinue
}

Write-Section "the printers now on this machine"
Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName |
    Format-Table -AutoSize | Out-String | Write-Output
