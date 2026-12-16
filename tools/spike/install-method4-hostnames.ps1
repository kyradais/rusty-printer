<#
.SYNOPSIS
    S02 spike: try the host names of BLUEPRINT §5.6 method 4.

.DESCRIPTION
    Tries `localhost`, `127.0.0.1` and the machine name as the host of the
    printer URI, with the same install method, and reports which one Windows
    accepts.

    Run this in an elevated PowerShell.

.EXAMPLE
    .\install-method4-hostnames.ps1
    .\install-method4-hostnames.ps1 -Port 47633
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [int]$LocalId = 1,
    [string]$DriverName = "Microsoft IPP Class Driver"
)

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

$machineName = $env:COMPUTERNAME

Write-Section "environment"
Write-Output "os:           $([System.Environment]::OSVersion.VersionString)"
Write-Output "is admin:     $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Write-Output "machine name: $machineName"
Write-Output "port:         $Port"

# The hosts to try, in the order of BLUEPRINT §5.6 method 4.
$hosts = @("localhost", "127.0.0.1", $machineName)

$results = @()

# `$host` is a read-only automatic variable in PowerShell, so the loop variable
# has another name.
foreach ($hostName in $hosts) {
    $printerName = "rusty-spike-$($hostName -replace '[^a-zA-Z0-9]', '-')"
    $uri = "http://${hostName}:$Port/p/$LocalId"

    Write-Section "trying $uri (printer name: $printerName)"

    $old = Get-Printer -Name $printerName -ErrorAction SilentlyContinue
    if ($old) {
        Remove-Printer -Name $printerName -ErrorAction SilentlyContinue
    }

    $ok = $false
    $message = ""
    try {
        Add-Printer -ConnectionName $uri -Name $printerName -ErrorAction Stop
        $ok = $true
    } catch {
        $message = $_.Exception.Message
        Write-Output "  Add-Printer -ConnectionName failed: $message"
        Write-Output "  trying the port method instead"
        $portName = "rusty-spike-$Port-$(($hostName -replace '[^a-zA-Z0-9]', '-'))"
        try {
            $existing = Get-PrinterPort -Name $portName -ErrorAction SilentlyContinue
            if ($existing) {
                Remove-PrinterPort -Name $portName -ErrorAction SilentlyContinue
            }
            Add-PrinterPort -Name $portName -PrinterHostAddress $hostName -PortNumber $Port -ErrorAction Stop
            Add-Printer -Name $printerName -DriverName $DriverName -PortName $portName -ErrorAction Stop
            $ok = $true
        } catch {
            $message = $_.Exception.Message
            Write-Output "  the port method failed too: $message"
        }
    }

    if ($ok) {
        Write-Output "  RESULT: OK"
    } else {
        Write-Output "  RESULT: FAILED"
    }
    $results += [PSCustomObject]@{
        Host     = $hostName
        Uri      = $uri
        Printer  = $printerName
        Accepted = $ok
        Message  = $message
    }
}

Write-Section "summary"
$results | Format-Table -AutoSize | Out-String | Write-Output

Write-Section "the printers now on this machine"
Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName, PrinterStatus |
    Format-Table -AutoSize | Out-String | Write-Output

Write-Section "next"
Write-Output "Print a page to the printer that was accepted and watch the spike log."
