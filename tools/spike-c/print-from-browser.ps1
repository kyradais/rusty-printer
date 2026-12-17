<#
.SYNOPSIS
    Prints an HTML page through the browser to a rusty-printer printer.

.DESCRIPTION
    This is the path a user really takes: a page in the browser, print, choose the printer.
    The browser is asked to print the page, so the driver gets a real document.

    Microsoft Edge is used, because it is on every Windows 10 and Windows 11. It is driven
    in the headless mode, so no window comes up:

        msedge --headless --disable-gpu --print-to-pdf="<file>" "<url>"

    The PDF that comes out is then handed to the printer with the printto verb of the shell.

    If Edge is not there, the script says so and does nothing, so the report stays honest.

.EXAMPLE
    .\print-from-browser.ps1 -ProfileId kasir -PrinterName "rusty-printer kasir"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ProfileId,
    [string]$PrinterName = "rusty-printer $ProfileId",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [string]$Url = "https://example.com",
    [int]$WaitSeconds = 30
)

$ErrorActionPreference = 'Continue'
$profileDir = Join-Path $SpoolRoot $ProfileId
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
$script:logPath = Join-Path $profileDir "print-browser.log"

function Say([string]$m) {
    Write-Output $m
    try { Add-Content -LiteralPath $script:logPath -Value $m -Encoding UTF8 } catch { }
}

Say "=== printing a page through the browser to '$PrinterName' ==="

# --- find the browser -------------------------------------------------------
$edge = $null
$candidates = @(
    "$env:ProgramFiles (x86)\Microsoft\Edge\Application\msedge.exe",
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe",
    "$env:LOCALAPPDATA\Microsoft\Edge\Application\msedge.exe"
)
foreach ($c in $candidates) {
    if ($c -and (Test-Path $c)) { $edge = $c; break }
}
if (-not $edge) {
    $found = Get-Command msedge.exe -ErrorAction SilentlyContinue
    if ($found) { $edge = $found.Source }
}
if (-not $edge) {
    Say "Microsoft Edge was NOT FOUND. It is on every Windows 10 and Windows 11, so this is odd."
    Say "the paths that were tried: $($candidates -join '; ')"
    Say "nothing was printed."
    exit 1
}
Say "the browser is: $edge"

# --- the page ---------------------------------------------------------------
$stamp = Get-Date -Format "HHmmssfff"
$rendered = Join-Path $env:TEMP "rusty-s02b-$ProfileId-$stamp.pdf"

Say "the page: $Url"
Say "the browser will render it to: $rendered"

# --- render it --------------------------------------------------------------
$args = @(
    "--headless",
    "--disable-gpu",
    "--no-pdf-header-footer",
    "--print-to-pdf=$rendered",
    $Url
)
try {
    $p = Start-Process -FilePath $edge -ArgumentList $args -PassThru -WindowStyle Hidden
    Say "the browser was started, the process id is $($p.Id)"
    $p.WaitForExit(30000) | Out-Null
} catch {
    Say "the browser could not be started: $($_.Exception.Message)"
    exit 1
}

if (-not (Test-Path $rendered)) {
    Say "THE BROWSER DID NOT WRITE THE FILE. It waited $($p.ExitCode) and left nothing at '$rendered'."
    Say "the url may be unreachable, or the headless mode is blocked by a policy."
    exit 1
}
Say "the browser rendered the page: $((Get-Item $rendered).Length) bytes"

# --- hand it to the printer -------------------------------------------------
try {
    Start-Process -FilePath $rendered -Verb printto -ArgumentList "`"$PrinterName`"" -WindowStyle Hidden
    Say "the PDF was handed to the printer '$PrinterName' with the printto verb"
} catch {
    Say "the printto verb failed: $($_.Exception.Message)"
    Say "trying the Shell object"
    try {
        $sh = New-Object -ComObject Shell.Application
        $sh.ShellExecute($rendered, "printto", "`"$PrinterName`"", "", 0)
        Say "the Shell object was called"
    } catch {
        Say "the Shell object failed too: $($_.Exception.Message)"
    }
}

# --- watch the port ---------------------------------------------------------
$portPath = Join-Path $profileDir "out.pdf"
$before = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue).Count
Say "the documents of the profile before the print: $before"

$deadline = (Get-Date).AddSeconds($WaitSeconds)
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    $now = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue).Count
    if ($now -le $before) { continue }
    Say "A DOCUMENT ARRIVED, the profile holds $now document(s) now"
    break
}
if ($now -le $before) {
    Say "nothing arrived in $WaitSeconds seconds."
    Say "the jobs in the spooler:"
    try {
        $jobs = @(Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue)
        foreach ($j in $jobs) { Say "  id=$($j.ID) name='$($j.DocumentName)' state=$($j.JobStatus) size=$($j.Size)" }
        if ($jobs.Count -eq 0) { Say "  (none)" }
    } catch { }
    Say "the windows that are waiting on the screen:"
    try {
        Get-Process -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowTitle -and $_.MainWindowTitle -match "Print|Save|Output" } |
            ForEach-Object { Say "  $($_.ProcessName) '$($_.MainWindowTitle)'" }
    } catch { }
}

Say "=== done ==="
