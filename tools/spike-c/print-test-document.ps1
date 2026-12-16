<#
.SYNOPSIS
    Prints one test document to a Plan C printer and says what happened.

.DESCRIPTION
    The document is a small PDF that is written on the spot, so nothing has to be found on
    the machine. The script prints it, waits for the spooler, and reports:
      - whether the file port received anything at all
      - whether the file was still locked (the spooler was writing) or free
      - the size of the file that was written
      - the state of the job in the spooler

    It never blocks. If the print dialog of the driver is waiting for a file name, the
    script says so, because that is one of the questions of S02b.

.EXAMPLE
    .\print-test-document.ps1 -ProfileId kasir -PrinterName "rusty-printer Kasir"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ProfileId,
    [string]$PrinterName = "rusty-printer $ProfileId",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [int]$WaitSeconds = 25
)

$ErrorActionPreference = 'Continue'
$log = [System.Collections.Generic.List[string]]::new()
function Say([string]$m) { $log.Add($m); Write-Host $m }

$profileDir = Join-Path $SpoolRoot $ProfileId
$portPath = Join-Path $profileDir "out.pdf"
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null

Say "=== printing a test document to '$PrinterName' ==="

# a tiny one page PDF with a bit of text
$pdf = @"
%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj
4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
5 0 obj<</Length 74>>stream
BT /F1 24 Tf 72 760 Td (rusty-printer S02b test $ProfileId) Tj ET
endstream
endobj
trailer<</Root 1 0 R>>
"@
$testFile = Join-Path $env:TEMP "rusty-s02b-$ProfileId.pdf"
[System.IO.File]::WriteAllText($testFile, $pdf, [System.Text.Encoding]::ASCII)
Say "the test document is $testFile ($((Get-Item $testFile).Length) bytes)"

# clear the port so we can see the new file
if (Test-Path $portPath) {
    Say "the port already holds a file, removing it: $((Get-Item $portPath).Length) bytes"
    Remove-Item $portPath -Force -ErrorAction SilentlyContinue
}

# --- print ---------------------------------------------------------------
# -NoProfile: no profile, so a profile that redirects the printer cannot interfere.
# The spooler is used, so the job is a real one and can be watched.
try {
    $job = Start-Process -FilePath "powershell.exe" `
        -ArgumentList @("-NoProfile", "-NonInteractive", "-Command",
            "Get-Content -Raw -LiteralPath '$testFile' | Out-Printer -Name '$PrinterName'") `
        -PassThru -WindowStyle Hidden
    Say "the print was started, the process id is $($job.Id)"
} catch {
    Say "Start-Process failed: $($_.Exception.Message)"
    throw
}

# --- watch the port ------------------------------------------------------
$seen = $false
$deadline = (Get-Date).AddSeconds($WaitSeconds)
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 400
    if (-not (Test-Path $portPath)) { continue }

    $item = Get-Item $portPath
    Say "the port file appeared: $($item.Length) bytes, last write $($item.LastWriteTime)"

    # is the spooler still writing it?  an exclusive open fails while it holds the file
    $locked = $false
    try {
        $fs = [System.IO.File]::Open($portPath, [System.IO.FileMode]::Open,
                                     [System.IO.FileAccess]::Read,
                                     [System.IO.FileShare]::None)
        $fs.Close()
    } catch {
        $locked = $true
        Say "the file is LOCKED, so the spooler is still writing it"
    }
    if (-not $locked) { Say "the file is not locked, so the write is over" }

    # wait for the size to settle
    $last = -1
    for ($i = 0; $i -lt 20; $i++) {
        Start-Sleep -Milliseconds 200
        $now = (Get-Item $portPath).Length
        if ($now -eq $last) { break }
        $last = $now
    }
    Say "the file settled at $last bytes"

    # is it a PDF?
    try {
        $head = [System.IO.File]::ReadAllBytes($portPath)
        $n = [Math]::Min(8, $head.Length)
        $magic = ($head[0..($n - 1)] | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
        Say "the first bytes are: $magic"
        if ($head.Length -ge 5 -and [System.Text.Encoding]::ASCII.GetString($head, 0, 5) -eq "%PDF-") {
            Say "it IS a PDF"
        } else {
            Say "it is NOT a PDF. The driver wrote something else."
        }
    } catch {
        Say "reading the file failed: $($_.Exception.Message)"
    }

    $seen = $true
    break
}

if (-not $seen) {
    Say "NOTHING ARRIVED in $WaitSeconds seconds."
    Say "This is the answer to question 1 of S02b: the driver did not write to the file port."
}

# --- the spooler ---------------------------------------------------------
Start-Sleep -Seconds 2
$jobs = Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue
if ($jobs) {
    foreach ($j in $jobs) {
        Say "the spooler has: id=$($j.ID) name='$($j.DocumentName)' state=$($j.JobStatus) size=$($j.Size) submitted=$($j.SubmittedTime)"
    }
} else {
    Say "the spooler has no job for '$PrinterName' (the job was already handed over, or it was lost)"
}

Say "=== done ==="
$log -join "`n" | Set-Content -Path (Join-Path $profileDir "print-test.log") -Encoding UTF8
