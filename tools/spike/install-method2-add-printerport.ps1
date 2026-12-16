<#
.SYNOPSIS
    S02 spike: install the loopback printer with method 2 (Add-PrinterPort + Add-Printer).

.DESCRIPTION
    Tries the second install method of BLUEPRINT §5.6:

        Add-PrinterPort -Name "rusty-spike-47633" -PrinterHostAddress 127.0.0.1 -PortNumber 47633
        Add-Printer -Name "<name>" -DriverName "Microsoft IPP Class Driver" -PortName "rusty-spike-47633"

    Run this in an elevated PowerShell.

.EXAMPLE
    .\install-method2-add-printerport.ps1
    .\install-method2-add-printerport.ps1 -Port 47633 -PrinterName "rusty-printer spike2"
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [string]$PrinterName = "rusty-printer spike2",
    [string]$DriverName = "Microsoft IPP Class Driver",
    [string]$PortName = ""
)

$ErrorActionPreference = "Continue"

if (-not $PortName) {
    $PortName = "rusty-spike-$Port"
}

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

Write-Section "environment"
Write-Output "os:            $([System.Environment]::OSVersion.VersionString)"
Write-Output "is admin:      $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Write-Output "printer name:  $PrinterName"
Write-Output "port name:     $PortName"
Write-Output "driver:        $DriverName"

Write-Section "removing an older printer and port with the same name"
# Every printer of this project goes first: a port cannot be removed while a
# printer still uses it, and the run on Windows failed with "The specified port
# already exists" because of exactly that.
Get-Printer -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "rusty-printer spike*" -or $_.Name -like "rusty-spike*" } |
    ForEach-Object {
        Write-Output "removing the printer '$($_.Name)'"
        Remove-Printer -Name $_.Name -ErrorAction SilentlyContinue
    }
Start-Sleep -Milliseconds 800

# A port that already points at the listener is reused. The details are read
# from the registry, because Get-PrinterPort leaves PortNumber and Protocol
# empty in PowerShell 5.1.
function Get-PortDetails($name) {
    $path = "HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\$name"
    if (-not (Test-Path $path)) { return $null }
    return Get-ItemProperty -Path $path -ErrorAction SilentlyContinue
}

$details = Get-PortDetails $PortName
if ($details -and $details.Port -eq $Port -and $details.HostAddress -eq "127.0.0.1") {
    Write-Output "the port '$PortName' already points at 127.0.0.1:$Port, so it is reused"
} else {
    # The port is removed and then the registry is checked. The spooler keeps
    # the port in the registry, and a port that is still in the registry makes
    # Add-PrinterPort say "The specified port already exists" even when it is
    # gone from the list.
    $oldPort = Get-PrinterPort -Name $PortName -ErrorAction SilentlyContinue
    if ($oldPort) {
        Write-Output "removing the older port '$PortName'"
        Remove-PrinterPort -Name $PortName -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 500
        if (Get-PrinterPort -Name $PortName -ErrorAction SilentlyContinue) {
            Write-Output "the port is still in the list, so the registry is cleaned"
            $registryPort = "HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\$PortName"
            if (Test-Path $registryPort) {
                Remove-Item $registryPort -Force -ErrorAction SilentlyContinue
                Start-Sleep -Milliseconds 500
            }
            if (Get-PrinterPort -Name $PortName -ErrorAction SilentlyContinue) {
                Write-Output "the port is still there, so a new name will be used"
                $PortName = "$PortName-$(Get-Random -Minimum 1000 -Maximum 9999)"
                Write-Output "the new port name is '$PortName'"
            } else {
                Write-Output "the port is gone"
            }
        } else {
            Write-Output "the port is gone"
        }
    } else {
        Write-Output "no port with that name"
    }
}

Write-Section "the IPP class driver"
$driver = Get-PrinterDriver -Name $DriverName -ErrorAction SilentlyContinue
if ($driver) {
    Write-Output "  driver found: $($driver.Name)"
} else {
    Write-Output "  driver NOT found: $DriverName"
    Write-Output "  the available IPP drivers:"
    Get-PrinterDriver -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "*IPP*" } |
        ForEach-Object { Write-Output "    $($_.Name)" }
    Write-Output "  Install the driver first, for example:"
    Write-Output "    Add-PrinterDriver -Name 'Microsoft IPP Class Driver'"
    Write-Output "  (this may need the printer driver package from the Windows update catalog)"
}

Write-Section "creating the port"
try {
    Add-PrinterPort -Name $PortName -PrinterHostAddress "127.0.0.1" -PortNumber $Port -ErrorAction Stop
    Write-Output "RESULT: the port was created"
} catch {
    Write-Output "RESULT: FAILED to create the port"
    Write-Output "  message: $($_.Exception.Message)"
    # The port may be there from an earlier run under another name.
    Write-Output "  the ports that are already there:"
    Get-PrinterPort -ErrorAction SilentlyContinue |
        Where-Object { $_.PortNumber -eq $Port } |
        ForEach-Object { Write-Output "    '$($_.Name)' (monitor: $($_.PortMonitor))" }
}

Write-Section "checking that the port is really there"
$madePort = Get-PrinterPort -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -eq $PortName } |
    Select-Object -First 1
$madeDetails = Get-PortDetails $PortName
if (-not $madePort -or -not $madeDetails) {
    Write-Output "RESULT: there is no port named '$PortName'"
    Write-Output "  the printer is not made, because it would point at a port that does not exist"
    Write-Output "  (that is the error 0x00000704, 'the specified port is unknown')"
    exit 1
}
Write-Output "  the port is there: address '$($madeDetails.HostAddress)', number $($madeDetails.Port), protocol $($madeDetails.Protocol), monitor '$($madeDetails.PortMonitor)'"

Write-Section "creating the printer"
try {
    Add-Printer -Name $PrinterName -DriverName $DriverName -PortName $PortName -ErrorAction Stop
    Write-Output "RESULT: OK - the printer was created"
    $made = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
    if ($made) {
        Write-Output "  the printer is on the port '$($made.PortName)' with the driver '$($made.DriverName)'"
    }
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

Write-Section "next"
Write-Output "Now print a page to '$PrinterName' and watch the spike log."
Write-Output "If the port or the driver was the problem, run install-method3-printui.ps1."
