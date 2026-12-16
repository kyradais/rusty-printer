<#
.SYNOPSIS
    S02 spike: install the loopback printer with method 1 (Add-Printer -ConnectionName).

.DESCRIPTION
    Tries the first install method of BLUEPRINT §5.6:

        Add-Printer -ConnectionName "http://127.0.0.1:47633/p/<id>"

    Prints exactly what happened, so the result can be pasted into
    docs/SPIKE-RESULTS.md.

    Run this in an elevated PowerShell (right click, "Run as administrator").

.EXAMPLE
    .\install-method1-add-printer.ps1
    .\install-method1-add-printer.ps1 -Port 47633 -LocalId 1 -PrinterName "rusty-printer spike"
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [int]$LocalId = 1,
    [string]$PrinterName = "rusty-printer spike"
)

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

Write-Section "environment"
Write-Output "os:            $([System.Environment]::OSVersion.VersionString)"
Write-Output "ps version:    $($PSVersionTable.PSVersion)"
Write-Output "is admin:      $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Write-Output "printer name:  $PrinterName"
Write-Output "printer uri:   http://127.0.0.1:$Port/p/$LocalId"

Write-Section "removing an older printer with the same name"
$old = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
if ($old) {
    Write-Output "found an older printer with that name, removing it"
    Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue
} else {
    Write-Output "no printer with that name yet"
}

Write-Section "the IPP class driver"
$drivers = Get-PrinterDriver -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "*IPP*" }
if ($drivers) {
    $drivers | ForEach-Object { Write-Output "  driver: $($_.Name)" }
} else {
    Write-Output "  NO IPP DRIVER FOUND"
    Write-Output "  Enable it with: Enable-WindowsOptionalFeature -Online -FeatureName Printing-PrintToPDFServices-Features"
    Write-Output "  or install the 'Internet Printing Client' optional feature."
}

Write-Section "installing with Add-Printer -ConnectionName"
try {
    Add-Printer -ConnectionName "http://127.0.0.1:$Port/p/$LocalId" -Name $PrinterName -ErrorAction Stop
    Write-Output "RESULT: OK - the printer was created"
} catch {
    Write-Output "RESULT: FAILED"
    Write-Output "  message: $($_.Exception.Message)"
    Write-Output "  type:    $($_.Exception.GetType().FullName)"
    if ($_.CategoryInfo) {
        Write-Output "  category: $($_.CategoryInfo.Category)"
        Write-Output "  reason:   $($_.CategoryInfo.Reason)"
    }
}

Write-Section "the printers now on this machine"
Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName, PrinterStatus |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "the ports now on this machine"
Get-PrinterPort -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "*47633*" -or $_.Name -like "IP_127.0.0.1*" } |
    Select-Object Name, PrinterHostAddress, PortNumber, Protocol |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "next"
Write-Output "Now print a page to '$PrinterName' and watch the spike log."
Write-Output "If the printer does not appear in the list above, run install-method2-add-printerport.ps1."
