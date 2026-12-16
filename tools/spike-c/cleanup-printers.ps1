<#
.SYNOPSIS
    Removes the printers and the file ports the spike installed.

.EXAMPLE
    .\cleanup-printers.ps1 -ProfileId kasir
    .\cleanup-printers.ps1 -All
#>
[CmdletBinding()]
param(
    [string]$ProfileId,
    [switch]$All,
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool"
)

$ErrorActionPreference = 'Continue'

$targets = @()
if ($All) {
    $targets = Get-Printer | Where-Object { $_.Name -like "rusty-printer*" -or $_.Name -like "rusty-spike*" }
} elseif ($ProfileId) {
    $targets = Get-Printer -Name "rusty-printer $ProfileId" -ErrorAction SilentlyContinue
}

if (-not $targets) {
    Write-Host "no rusty printer to remove"
} else {
    foreach ($t in $targets) {
        Write-Host "removing the printer '$($t.Name)' (port $($t.PortName))"
        Remove-Printer -Name $t.Name -ErrorAction SilentlyContinue
        if ($t.PortName -and $t.PortName -notlike "*:*" -and $t.PortName -like "*$SpoolRoot*") {
            Write-Host "removing the file port '$($t.PortName)'"
            Remove-PrinterPort -Name $t.PortName -ErrorAction SilentlyContinue
        }
    }
}

# the ports that are left over, by name
if (Test-Path $SpoolRoot) {
    Get-ChildItem -Path $SpoolRoot -Directory -ErrorAction SilentlyContinue | ForEach-Object {
        $p = Join-Path $_.FullName "out.pdf"
        $port = Get-PrinterPort -Name $p -ErrorAction SilentlyContinue
        if ($port) {
            Write-Host "removing the leftover file port '$p'"
            Remove-PrinterPort -Name $p -ErrorAction SilentlyContinue
        }
    }
}

Write-Host "=== the printers that are left ==="
Get-Printer | Where-Object { $_.Name -like "rusty*" } | ForEach-Object {
    Write-Host "  $($_.Name)  driver=$($_.DriverName)  port=$($_.PortName)"
}
Write-Host "=== the file ports that are left ==="
Get-PrinterPort | Where-Object { $_.Name -like "$SpoolRoot*" } | ForEach-Object {
    Write-Host "  $($_.Name)"
}
