<#
.SYNOPSIS
    S02 spike: put the components of the printing stack back in place.

.DESCRIPTION
    The Microsoft IPP Class Driver (ippclass.dll) does the rendering and the
    translation of the job into IPP, but the sending is done by the IPP port
    monitor (ippmon.dll). Without ippmon.dll the spooler has nothing to talk
    IPP with, and it throws the job away without a word.

    On the machine of the test the feature "Internet Printing Client" was
    reported as Enabled while ippmon.dll was not on the disk. That is a broken
    feature payload, and the repair is the standard one: restore the component
    store and turn the feature on again with all of its payload.

    Run this in an elevated PowerShell. It takes a while, because DISM and SFC
    are slow.

.EXAMPLE
    .\repair-printing-components.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = "Continue"

function Write-Section($title) {
    Write-Output ""
    Write-Output "=== $title ==="
}

function Test-Component($name) {
    $path = Join-Path $env:windir "System32\$name"
    return Test-Path $path
}

Write-Section "the state before the repair"
foreach ($file in @("ippmon.dll", "ippclass.dll", "inetpp.dll", "inetppui.dll", "tcpmon.dll")) {
    if (Test-Component $file) {
        Write-Output "  ${file}: there"
    } else {
        Write-Output "  ${file}: MISSING"
    }
}
$feature = "Printing-Foundation-InternetPrinting-Client"
$state = Get-WindowsOptionalFeature -Online -FeatureName $feature -ErrorAction SilentlyContinue
Write-Output "  the feature '$feature': $(if ($state) { $state.State } else { '<unknown>' })"

Write-Section "turning the feature on with all of its payload"
# The feature was reported as Enabled while the file was not on the disk, so
# it is turned off first and then on again. That is the way to get the payload
# back when the state and the files do not agree.
try {
    Disable-WindowsOptionalFeature -Online -FeatureName $feature -NoRestart -ErrorAction Stop |
        Out-Null
    Write-Output "the feature was turned off"
} catch {
    Write-Output "the feature could not be turned off: $($_.Exception.Message)"
}
Start-Sleep -Seconds 2
try {
    Enable-WindowsOptionalFeature -Online -FeatureName $feature -All -NoRestart -ErrorAction Stop |
        Out-Null
    Write-Output "the feature was turned on with all of its payload"
} catch {
    Write-Output "the feature could not be turned on: $($_.Exception.Message)"
}

Write-Section "restoring the component store"
# The component store is the place the payload of the feature comes from. A
# broken store is the usual reason for a feature that says it is on while its
# files are not there.
try {
    & dism.exe /Online /Cleanup-Image /RestoreHealth /NoRestart 2>&1 |
        Select-Object -Last 8 | ForEach-Object { Write-Output "  $_" }
    Write-Output "the exit code of dism: $LASTEXITCODE"
} catch {
    Write-Output "dism failed: $($_.Exception.Message)"
}

Write-Section "checking the files of the system"
try {
    & sfc.exe /scannow 2>&1 | Select-Object -Last 6 | ForEach-Object { Write-Output "  $_" }
} catch {
    Write-Output "sfc failed: $($_.Exception.Message)"
}

Write-Section "the state after the repair"
$missing = $false
foreach ($file in @("ippmon.dll", "ippclass.dll", "inetpp.dll", "inetppui.dll")) {
    if (Test-Component $file) {
        Write-Output "  ${file}: there"
    } else {
        Write-Output "  ${file}: MISSING"
        $missing = $true
    }
}
$state = Get-WindowsOptionalFeature -Online -FeatureName $feature -ErrorAction SilentlyContinue
Write-Output "  the feature '$feature': $(if ($state) { $state.State } else { '<unknown>' })"

Write-Section "the verdict"
if (Test-Component "ippmon.dll") {
    Write-Output "GOOD: ippmon.dll is there, so an Internet Port can be made and the IPP class driver can send a job."
} else {
    Write-Output "BAD: ippmon.dll is still missing. The Microsoft IPP Class Driver cannot send a job on this machine."
    Write-Output "     The IPP path of this spike needs a machine with the Internet Printing Client in working order."
}
if ($missing) {
    Write-Output "WARNING: some files of the printing stack are still missing."
}
