<#
.SYNOPSIS
    Runs the whole S02b spike on Windows and gathers the answers.

.DESCRIPTION
    The report is written **as the run goes on**, not at the end. If the script dies halfway,
    the report is still there with everything that happened up to that point. That is the
    whole point: an empty result folder told us nothing.

    The order:
      1. check the machine
      2. install the printer of the profile (file port + driver + locked settings)
      3. start the watcher (spike_c.exe), so it sees the file the driver writes
      4. print a test document
      5. print a second one, to answer the overwrite question
      6. print to the second profile, to answer the multi profile question
      7. stop the watcher and collect everything

.EXAMPLE
    .\run-spike-c.ps1 -ProfileId kasir
    .\run-spike-c.ps1 -ProfileId kasir -SecondProfileId struk
#>
[CmdletBinding()]
param(
    [string]$ProfileId = "kasir",
    [string]$SecondProfileId = "",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [string]$WatcherExe = ".\spike_c.exe",
    [switch]$Manual,
    [switch]$Browser
)

$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$resultDir = Join-Path $here "result"
New-Item -ItemType Directory -Force -Path $resultDir | Out-Null
$reportPath = Join-Path $resultDir "report.txt"

# The report is appended to on every line, so a crash still leaves a report behind.
$script:reportFile = $reportPath
function Say([string]$m) {
    Write-Host $m
    try { Add-Content -LiteralPath $script:reportFile -Value $m -Encoding UTF8 } catch { }
}

Say "===== rusty-printer S02b spike ====="
Say "the computer: $env:COMPUTERNAME"
Say "the time: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
Say "the scripts are in: $here"
Say "the result folder is: $resultDir"
Say ""

# --- 0. the machine ------------------------------------------------------
Say "--- 0. the machine ---"
try {
    $os = Get-CimInstance Win32_OperatingSystem
    Say "the os: $($os.Caption) $($os.Version) build $($os.BuildNumber)"
} catch { Say "the os could not be read: $($_.Exception.Message)" }

try {
    $wi = [Security.Principal.WindowsIdentity]::GetCurrent()
    $pr = New-Object Security.Principal.WindowsPrincipal($wi)
    Say "the user is admin: $($pr.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"
} catch { Say "the admin check failed: $($_.Exception.Message)" }

$driver = $null
try { $driver = Get-PrinterDriver -Name "Microsoft Print To PDF" -ErrorAction SilentlyContinue } catch { }
Say "the driver 'Microsoft Print To PDF' is present: $([bool]$driver)"
try {
    $names = @(Get-PrinterDriver -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    Say "the drivers on this machine ($($names.Count)): $($names -join ', ')"
} catch { Say "the driver list could not be read: $($_.Exception.Message)" }

try {
    $spooler = Get-Service Spooler -ErrorAction SilentlyContinue
    Say "the spooler service: $($spooler.Status)"
} catch { Say "the spooler service could not be read: $($_.Exception.Message)" }
Say ""

# --- 1. install ----------------------------------------------------------
Say "--- 1. install the printer of the profile ---"
try {
    & (Join-Path $here "install-fileport-printer.ps1") -ProfileId $ProfileId -SpoolRoot $SpoolRoot 2>&1 |
        ForEach-Object { Say "$_" }
    Say "the install script finished without throwing"
    Say "the printers now:"
    Get-Printer -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "rusty*" } |
        ForEach-Object { Say "  '$($_.Name)' driver='$($_.DriverName)' port='$($_.PortName)'" }
} catch {
    Say "THE INSTALL SCRIPT THREW: $($_.Exception.Message)"
    Say "the exception: $($_.Exception.GetType().FullName)"
    Say "the place: $($_.InvocationInfo.ScriptName):$($_.InvocationInfo.ScriptLineNumber) $($_.InvocationInfo.Line.Trim())"
    Say "continuing, so the rest of the run still happens"
}
Say ""

if ($SecondProfileId) {
    Say "--- 1b. install the printer of the second profile ---"
    try {
        & (Join-Path $here "install-fileport-printer.ps1") -ProfileId $SecondProfileId -PrinterName "rusty-printer $SecondProfileId" -SpoolRoot $SpoolRoot 2>&1 |
            ForEach-Object { Say "$_" }
    } catch {
        Say "THE INSTALL SCRIPT THREW for the second profile: $($_.Exception.Message)"
    }
    Say ""
}

# what does Windows think of the printers now?
Say "--- the printers that exist now ---"
try {
    Get-Printer -ErrorAction SilentlyContinue | ForEach-Object {
        Say "  '$($_.Name)' driver='$($_.DriverName)' port='$($_.PortName)' type=$($_.Type)"
    }
} catch { Say "Get-Printer failed: $($_.Exception.Message)" }
Say "--- the file ports that exist now ---"
try {
    Get-PrinterPort -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "$SpoolRoot*" } | ForEach-Object {
        Say "  '$($_.Name)' host='$($_.PrinterHostAddress)' number='$($_.PortNumber)' protocol='$($_.Protocol)'"
    }
} catch { Say "Get-PrinterPort failed: $($_.Exception.Message)" }
Say ""

# --- 2. the watcher ------------------------------------------------------
Say "--- 2. start the watcher ---"
$profiles = @($ProfileId)
if ($SecondProfileId) { $profiles += $SecondProfileId }

$watcherLogInResult = Join-Path $resultDir "spike-c.log"
$watcherArgs = @("--spool", $SpoolRoot, "--log", $watcherLogInResult)
foreach ($p in $profiles) { $watcherArgs += @("--profile", $p) }

$watcher = $null
if (Test-Path $WatcherExe) {
    try {
        $watcher = Start-Process -FilePath $WatcherExe -ArgumentList $watcherArgs -PassThru -WindowStyle Hidden
        Say "the watcher started, the process id is $($watcher.Id), the arguments are: $($watcherArgs -join ' ')"
        Start-Sleep -Seconds 2
        if ($watcher.HasExited) {
            Say "THE WATCHER DIED RIGHT AWAY, the exit code is $($watcher.ExitCode)"
        } else {
            Say "the watcher is still running"
        }
    } catch {
        Say "the watcher could not be started: $($_.Exception.Message)"
    }
} else {
    Say "the watcher '$WatcherExe' is NOT THERE. Build it with:"
    Say "   cargo build --release --target x86_64-pc-windows-gnu -p rusty-client --bin spike_c"
    Say "and copy the exe next to this script."
}
Say ""

# --- 3. print ------------------------------------------------------------
if ($Browser) {
    Say "--- 3. BROWSER MODE: the page is printed through Microsoft Edge ---"
    & (Join-Path $here "print-from-browser.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot 2>&1 |
        ForEach-Object { Say "$_" }
    Say ""
    Say "--- 3b. the second page ---"
    Start-Sleep -Seconds 6
    & (Join-Path $here "print-from-browser.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot -Url "https://www.wikipedia.org" 2>&1 |
        ForEach-Object { Say "$_" }
    Say ""
} elseif ($Manual) {
    Say "--- 3. MANUAL MODE: the human prints, the script only watches ---"
    Say "the watcher is running, so the documents will be taken out of the port"
    Say ""
    Say ">>> OPEN A DOCUMENT IN WORD OR IN THE BROWSER NOW."
    Say ">>> Print it to 'rusty-printer $ProfileId'."
    Say ">>> The script is watching for the document. It waits up to 120 seconds."
    Say ""
    & (Join-Path $here "watch-for-print.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot -WaitSeconds 120 2>&1 |
        ForEach-Object { Say "$_" }
    Say ""
    Say "--- 3b. the second manual print ---"
    & (Join-Path $here "watch-for-print.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot -WaitSeconds 120 2>&1 |
        ForEach-Object { Say "$_" }
    Say ""
} else {
Say "--- 3. print the first document ---"
if ($watcher -and $watcher.HasExited) {
    Say "THE WATCHER IS DEAD before the first print, the exit code is $($watcher.ExitCode)"
} elseif ($watcher) {
    Say "the watcher is alive before the print"
}
try {
    & (Join-Path $here "print-test-document.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot 2>&1 |
        ForEach-Object { Say "$_" }
} catch {
    Say "THE PRINT SCRIPT THREW: $($_.Exception.Message)"
    Say "the place: $($_.InvocationInfo.ScriptName):$($_.InvocationInfo.ScriptLineNumber) $($_.InvocationInfo.Line.Trim())"
}
Say ""

Say "--- 4. print the second document, right after it (the overwrite question) ---"
if ($watcher -and $watcher.HasExited) {
    Say "THE WATCHER IS DEAD before the second print, the exit code is $($watcher.ExitCode)"
}
Say "waiting 6 seconds, so the watcher has time to take the first document"
Start-Sleep -Seconds 6
try {
    & (Join-Path $here "print-test-document.ps1") -ProfileId $ProfileId -PrinterName "rusty-printer $ProfileId" -SpoolRoot $SpoolRoot 2>&1 |
        ForEach-Object { Say "$_" }
} catch { Say "THE PRINT SCRIPT THREW: $($_.Exception.Message)" }
Say ""

if ($SecondProfileId) {
    Say "--- 5. print to the second profile (the multi profile question) ---"
    try {
        & (Join-Path $here "print-test-document.ps1") -ProfileId $SecondProfileId -PrinterName "rusty-printer $SecondProfileId" -SpoolRoot $SpoolRoot 2>&1 |
            ForEach-Object { Say "$_" }
    } catch { Say "THE PRINT SCRIPT THREW: $($_.Exception.Message)" }
    Say ""
}
}

# --- 6. collect ----------------------------------------------------------
Say "--- 6. collect ---"
Start-Sleep -Seconds 2
if ($watcher -and -not $watcher.HasExited) {
    Stop-Process -Id $watcher.Id -Force -ErrorAction SilentlyContinue
    Say "the watcher was stopped"
}

$watcherLog = $watcherLogInResult
if (-not (Test-Path $watcherLog)) {
    # the watcher may have used the old place
    $watcherLog = Join-Path $SpoolRoot "spike-c.log"
}
if (Test-Path $watcherLog) {
    if ($watcherLog -ne $watcherLogInResult) {
        Copy-Item $watcherLog $watcherLogInResult -Force
    }
    Say "the watcher log was copied to the result folder"
    Say "---- the watcher log ----"
    Get-Content $watcherLog | ForEach-Object { Say "$_" }
    Say "---- end of the watcher log ----"
} else {
    Say "THERE IS NO WATCHER LOG at '$watcherLog'. The watcher did not run."
}

foreach ($p in $profiles) {
    $dir = Join-Path $SpoolRoot $p
    $taken = @(Get-ChildItem -Path $dir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)

    # the documents go into the result folder, so they can be looked at
    $docDir = Join-Path $resultDir "documents-$p"
    New-Item -ItemType Directory -Force -Path $docDir | Out-Null
    foreach ($d in $taken) {
        Copy-Item $d.FullName (Join-Path $docDir $d.Name) -Force -ErrorAction SilentlyContinue
    }

    # The size of the page of every document, so the paper question is measured and not
    # guessed. A PDF says its page size in the MediaBox.
    Say "the page size of every document:"
    foreach ($d in $taken) {
        try {
            $bytes = [System.IO.File]::ReadAllBytes($d.FullName)
            # Latin1 does not exist on the .NET Framework of Windows 10, the encoding
            # number 28591 is the same thing and works everywhere.
            $text = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes)
            $m = [regex]::Match($text, '/MediaBox\s*\[\s*([\d\.\s]+)\]')
            if ($m.Success) {
                $v = ($m.Groups[1].Value -split '\s+') | Where-Object { $_ } | ForEach-Object { [double]$_ }
                if ($v.Count -ge 4) {
                    $w = [Math]::Round($v[2] - $v[0]); $h = [Math]::Round($v[3] - $v[1])
                    $name = if ([Math]::Abs($w - 595.32) -lt 2 -and [Math]::Abs($h - 841.92) -lt 2) { "A4" }
                            elseif ([Math]::Abs($w - 612) -lt 2 -and [Math]::Abs($h - 792) -lt 2) { "Letter" }
                            else { "?" }
                    Say "  $($d.Name): $($w) x $($h) points  ($name)"
                } else {
                    Say "  $($d.Name): the MediaBox is odd: $($m.Groups[1].Value)"
                }
            } else {
                Say "  $($d.Name): no MediaBox in the file"
            }
        } catch {
            Say "  $($d.Name): the page size could not be read: $($_.Exception.Message)"
        }
    }
    Say "the documents of profile $p that the watcher took: $($taken.Count)"
    foreach ($t in $taken) {
        try {
            $bytes = [System.IO.File]::ReadAllBytes($t.FullName)
            $n = [Math]::Min(8, $bytes.Length)
            $magic = ($bytes[0..($n - 1)] | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
            Say "  $($t.Name)  $($t.Length) bytes  head=$magic"
        } catch { Say "  $($t.Name)  $($t.Length) bytes  (the bytes could not be read)" }
    }
    $portFile = Join-Path $dir "out.pdf"
    Say "  the port file is still there: $(Test-Path $portFile)"
}

Say ""
Say "===== end of the report ====="
Write-Host ""
Write-Host "the result folder is: $resultDir"
Write-Host "send that folder back to the agent."
