<#
.SYNOPSIS
    Runs the whole S02b spike on Windows and gathers the answers.

.DESCRIPTION
    The order matters:
      1. check the machine
      2. install the printer of the profile (file port + driver + locked DEVMODE)
      3. start the watcher (spike_c.exe), so it sees the file the driver writes
      4. print a test document
      5. print a second one, to answer the overwrite question
      6. print to the second profile, to answer the multi profile question
      7. stop the watcher and collect everything

    Everything ends up in the result folder, so the human only has to send that folder back.

.EXAMPLE
    .\run-spike-c.ps1 -ProfileId kasir
    .\run-spike-c.ps1 -ProfileId kasir -SecondProfileId struk
#>
[CmdletBinding()]
param(
    [string]$ProfileId = "kasir",
    [string]$SecondProfileId = "",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [string]$WatcherExe = ".\spike_c.exe"
)

$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$resultDir = Join-Path $here "result"
New-Item -ItemType Directory -Force -Path $resultDir | Out-Null

$report = [System.Collections.Generic.List[string]]::new()
function Say([string]$m) { $report.Add($m); Write-Host $m }

Say "===== rusty-printer S02b spike ====="
Say "the computer: $env:COMPUTERNAME"
Say "the os: $((Get-CimInstance Win32_OperatingSystem).Caption) $((Get-CimInstance Win32_OperatingSystem).Version)"
Say "the user is admin: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
Say "the time: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
Say ""

# --- 1. the machine ------------------------------------------------------
Say "--- 1. the machine ---"
$driver = Get-PrinterDriver -Name "Microsoft Print To PDF" -ErrorAction SilentlyContinue
Say "the driver 'Microsoft Print To PDF' is present: $([bool]$driver)"
if (-not $driver) {
    Say "  the drivers on this machine: $((Get-PrinterDriver | Select-Object -ExpandProperty Name) -join ', ')"
    Say "  IF IT IS MISSING: the 'Microsoft Print To PDF' driver comes with the 'Print-to-PDF' Windows"
    Say "  optional feature. Turn it on in Settings > Optional features, or with DISM:"
    Say "     dism /online /enable-feature /featurename:Printing-PrintToPDFServices-Features"
}
$spooler = Get-Service Spooler -ErrorAction SilentlyContinue
Say "the spooler service: $($spooler.Status)"
Say ""

# --- 2. install ----------------------------------------------------------
Say "--- 2. install the printer of the profile ---"
& (Join-Path $here "install-fileport-printer.ps1") -ProfileId $ProfileId -SpoolRoot $SpoolRoot 2>&1 | ForEach-Object { Say $_ }
Say ""
if ($SecondProfileId) {
    Say "--- 2b. install the printer of the second profile ---"
    & (Join-Path $here "install-fileport-printer.ps1") -ProfileId $SecondProfileId -PrinterName "rusty-printer $SecondProfileId" -SpoolRoot $SpoolRoot 2>&1 | ForEach-Object { Say $_ }
    Say ""
}

# --- 3. the watcher ------------------------------------------------------
Say "--- 3. start the watcher ---"
$profiles = @($ProfileId)
if ($SecondProfileId) { $profiles += $SecondProfileId }

$watcherArgs = @("--spool", $SpoolRoot)
foreach ($p in $profiles) { $watcherArgs += @("--profile", $p) }

$watcher = $null
if (Test-Path $WatcherExe) {
    $watcher = Start-Process -FilePath $WatcherExe -ArgumentList $watcherArgs -PassThru -WindowStyle Hidden
    Say "the watcher started, the process id is $($watcher.Id), the arguments are: $($watcherArgs -join ' ')"
} else {
    Say "the watcher '$WatcherExe' is NOT THERE. Build it with:"
    Say "   cargo build --release --target x86_64-pc-windows-gnu -p rusty-client --bin spike_c"
    Say "and copy the exe next to this script."
}
Start-Sleep -Seconds 2
Say ""

# --- 4. print ------------------------------------------------------------
Say "--- 4. print the first document ---"
& (Join-Path $here "print-test-document.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot 2>&1 | ForEach-Object { Say $_ }
Say ""
Say "--- 5. print the second document, right after it (the overwrite question) ---"
& (Join-Path $here "print-test-document.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot 2>&1 | ForEach-Object { Say $_ }
Say ""

if ($SecondProfileId) {
    Say "--- 6. print to the second profile (the multi profile question) ---"
    & (Join-Path $here "print-test-document.ps1") -ProfileId $SecondProfileId -PrinterName "rusty-printer $SecondProfileId" -SpoolRoot $SpoolRoot 2>&1 | ForEach-Object { Say $_ }
    Say ""
}

# --- 7. collect ----------------------------------------------------------
Say "--- 7. collect ---"
Start-Sleep -Seconds 2
if ($watcher -and -not $watcher.HasExited) {
    Stop-Process -Id $watcher.Id -Force -ErrorAction SilentlyContinue
    Say "the watcher was stopped"
}

$watcherLog = Join-Path $SpoolRoot "spike-c.log"
if (Test-Path $watcherLog) {
    Copy-Item $watcherLog (Join-Path $resultDir "spike-c.log") -Force
    Say "the watcher log was copied to the result folder"
    Say "---- the watcher log ----"
    Get-Content $watcherLog | ForEach-Object { Say $_ }
    Say "---- end of the watcher log ----"
} else {
    Say "THERE IS NO WATCHER LOG at '$watcherLog'. The watcher did not run."
}

# the documents that came out
foreach ($p in $profiles) {
    $dir = Join-Path $SpoolRoot $p
    $taken = Get-ChildItem -Path $dir -Filter "job-*.pdf" -ErrorAction SilentlyContinue
    Say "the documents of profile $p that the watcher took: $($taken.Count)"
    foreach ($t in $taken) {
        $bytes = [System.IO.File]::ReadAllBytes($t.FullName)
        $n = [Math]::Min(8, $bytes.Length)
        $magic = ($bytes[0..($n - 1)] | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
        Say "  $($t.Name)  $($t.Length) bytes  head=$magic"
    }
    $portFile = Join-Path $dir "out.pdf"
    Say "  the port file is still there: $(Test-Path $portFile)"
}

Say ""
Say "===== end of the report ====="
$report -join "`n" | Set-Content -Path (Join-Path $resultDir "report.txt") -Encoding UTF8

# put the documents in the result folder too
foreach ($p in $profiles) {
    $dir = Join-Path $SpoolRoot $p
    $dest = Join-Path $resultDir "documents-$p"
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    Get-ChildItem -Path $dir -Filter "job-*.pdf" -ErrorAction SilentlyContinue | Copy-Item -Destination $dest -Force
    if (Test-Path (Join-Path $dir "out.pdf")) {
        Copy-Item (Join-Path $dir "out.pdf") (Join-Path $dest "out.pdf.left-behind.pdf") -Force
    }
}

Write-Host ""
Write-Host "the result folder is: $resultDir"
Write-Host "send that folder back to the agent."
