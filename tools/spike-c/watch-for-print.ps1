<#
.SYNOPSIS
    Watches the spool while the human prints by hand from another app.

.DESCRIPTION
    The automatic print of `print-test-document.ps1` goes through the shell, and the shell
    may hand a PDF to a PDF application, which then shows a print dialog. That dialog is
    not in our session, so the script cannot close it and the next print never starts.

    This script does not print anything itself. It only watches, so the human can do the
    real thing: open the document in Word or in the browser, press print, pick
    "rusty-printer <profile>" and press print again. That is the path that matters, because
    it is the path the product has to support.

    The script says how many documents are there before and after, so the report shows
    whether the print of the human arrived.

.EXAMPLE
    .\watch-for-print.ps1 -ProfileId kasir -PrinterName "rusty-printer kasir" -WaitSeconds 90
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ProfileId,
    [string]$PrinterName = "rusty-printer $ProfileId",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [int]$WaitSeconds = 90
)

$ErrorActionPreference = 'Continue'
$profileDir = Join-Path $SpoolRoot $ProfileId
$portPath = Join-Path $profileDir "out.pdf"
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null

function Say([string]$m) {
    Write-Output $m
    try { Add-Content -LiteralPath $script:logPath -Value $m -Encoding UTF8 } catch { }
}
$script:logPath = Join-Path $profileDir "watch-for-print.log"

Say "=== watch for a print of the human ==="
Say "the profile folder: $profileDir"
Say "the port to watch: $portPath"

$before = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)
Say "the documents there now: $($before.Count) ($(($before | ForEach-Object { $_.Name }) -join ', '))"

Say ""
Say ">>> NOW: open a document in Word or in the browser, press print, choose"
Say ">>> '$PrinterName', and press print. The script is watching."
Say ""

$deadline = (Get-Date).AddSeconds($WaitSeconds)
$seen = $false
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500

    $now = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)
    if ($now.Count -le $before.Count) { continue }

    $new = $now | Where-Object { $before.Name -notcontains $_.Name }
    foreach ($n in $new) {
        Say "A DOCUMENT ARRIVED: $($n.Name)  $($n.Length) bytes"
        try {
            $bytes = [System.IO.File]::ReadAllBytes($n.FullName)
            $k = [Math]::Min(8, $bytes.Length)
            if ($k -gt 0) {
                $magic = ($bytes[0..($k - 1)] | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
                Say "  the first bytes are: $magic"
                if ($bytes.Length -ge 5 -and [System.Text.Encoding]::ASCII.GetString($bytes, 0, 5) -eq "%PDF-") {
                    Say "  it IS a PDF"
                } else {
                    Say "  it is NOT a PDF"
                }
            }
        } catch { Say "  the bytes could not be read: $($_.Exception.Message)" }
    }
    Say "the documents of the profile now: $($now.Count)"
    $seen = $true
    break
}

if (-not $seen) {
    Say "nothing arrived in $WaitSeconds seconds."
    Say "the job in the spooler:"
    try {
        $jobs = @(Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue)
        foreach ($j in $jobs) { Say "  id=$($j.ID) name='$($j.DocumentName)' state=$($j.JobStatus) size=$($j.Size)" }
        if ($jobs.Count -eq 0) { Say "  (none)" }
    } catch { Say "  Get-PrintJob failed: $($_.Exception.Message)" }
    Say "the printer itself:"
    try {
        $p = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
        if ($p) { Say "  status=$($p.PrinterStatus) jobcount=$($p.JobCount) workoffline=$($p.WorkOffline)" }
    } catch { }
}

Say "=== done ==="
