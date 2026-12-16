<#
.SYNOPSIS
    S02 spike: install the loopback printer with method 3 (printui.dll).

.DESCRIPTION
    Tries the third install method of BLUEPRINT §5.6:

        rundll32 printui.dll,PrintUIEntry /if /b "<name>" /m "Microsoft IPP Class Driver" /r "<uri>"

    Run this in an elevated PowerShell. The exit code of rundll32 is printed,
    because printui.dll reports failures through the exit code only.

.EXAMPLE
    .\install-method3-printui.ps1
    .\install-method3-printui.ps1 -Port 47633 -PrinterName "rusty-printer spike3"
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [int]$LocalId = 1,
    [string]$PrinterName = "rusty-printer spike3",
    [string]$DriverName = "Microsoft IPP Class Driver"
)

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

$uri = "http://127.0.0.1:$Port/p/$LocalId"

Write-Section "environment"
Write-Output "os:         $([System.Environment]::OSVersion.VersionString)"
Write-Output "is admin:   $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Write-Output "printer:    $PrinterName"
Write-Output "driver:     $DriverName"
Write-Output "uri:        $uri"

Write-Section "removing an older printer with the same name"
$old = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
if ($old) {
    Write-Output "removing it"
    Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue
} else {
    Write-Output "no printer with that name yet"
}

Write-Section "running printui.dll"
$arguments = "printui.dll,PrintUIEntry /if /b `"$PrinterName`" /m `"$DriverName`" /r `"$uri`""
Write-Output "rundll32 $arguments"

$process = Start-Process -FilePath "rundll32.exe" -ArgumentList $arguments -Wait -PassThru -NoNewWindow
Write-Output "exit code: $($process.ExitCode)"
switch ($process.ExitCode) {
    0       { Write-Output "RESULT: OK - printui.dll reported success" }
    default { Write-Output "RESULT: printui.dll reported failure (exit code $($process.ExitCode))" }
}

Write-Section "the printers now on this machine"
Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName, PrinterStatus |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "next"
Write-Output "Now print a page to '$PrinterName' and watch the spike log."
Write-Output "If this did not work either, run install-method4-hostnames.ps1."
