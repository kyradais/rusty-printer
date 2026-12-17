<#
.SYNOPSIS
    Prints one test document to a Plan C printer and says what happened.

.DESCRIPTION
    The document is a real PDF, printed through the Windows printing API, so the driver gets
    a document and not a text file. Two ways are tried, because they fail differently:

      A. the PDF is handed to the driver as a file, with the *Microsoft Print To PDF* driver.
      B. a page with text is printed through PrintDocument, which every driver understands.

    The script reports:
      - whether the file port received anything at all
      - whether the file was still locked (the spooler was writing) or free
      - the size of the file that was written
      - the first bytes, so it is visible whether it is a PDF
      - the state of the job in the spooler
      - whether a dialog is waiting on the screen (the PORTPROMPT case)

    It never blocks forever. If the driver is waiting for a file name, the script says so.

.EXAMPLE
    .\print-test-document.ps1 -ProfileId kasir -PrinterName "rusty-printer Kasir"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ProfileId,
    [string]$PrinterName = "rusty-printer $ProfileId",
    [string]$SpoolRoot = "$env:ProgramData\RustyPrinter\client\spool",
    [int]$WaitSeconds = 30,
    # The paper size of Word, as the number of wdPaperSize. 7 is A4, 2 is Letter.
    [int]$WordPaperSize = 7,
    [string]$Orientation = "portrait"
)

$ErrorActionPreference = 'Continue'
$log = [System.Collections.Generic.List[string]]::new()
$profileDir = Join-Path $SpoolRoot $ProfileId
$logPath = Join-Path $profileDir "print-test.log"
function Say([string]$m) {
    $log.Add($m)
    # Write-Output, so the caller captures it through the pipeline. Write-Host does not
    # go to the success stream, so the caller would see nothing at all.
    Write-Output $m
    # written as we go, so a crash still leaves a log behind
    try { Add-Content -LiteralPath $script:logPath -Value $m -Encoding UTF8 } catch { }
}


$portPath = Join-Path $profileDir "out.pdf"
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null

Say "=== printing a test document to '$PrinterName' ==="
Say "the port to watch: $portPath"

# --- a real, small PDF ------------------------------------------------------
# A PDF that a viewer and the driver both accept, with a byte count that is correct.
function New-TestPdf([string]$Text) {
    $content = "BT /F1 24 Tf 72 760 Td ($Text) Tj ET"
    $objects = @(
        "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj",
        "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj",
        "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj",
        "4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj",
        "5 0 obj<</Length $($content.Length)>>stream`n$content`nendstream`nendobj"
    )
    $pdf = "%PDF-1.4`n" + ($objects -join "`n") + "`ntrailer<</Size 6/Root 1 0 R>>`n%%EOF`n"
    return $pdf
}

# A fresh file every time, so the second print cannot be the first file again and the
# PDF reader of Windows cannot keep it open from the last print.
$stamp = Get-Date -Format "HHmmssfff"
$testFile = Join-Path $env:TEMP "rusty-s02b-$ProfileId-$stamp.pdf"
[System.IO.File]::WriteAllText($testFile, (New-TestPdf "rusty-printer S02b test $ProfileId"), [System.Text.Encoding]::ASCII)
Say "the test document is $testFile ($((Get-Item $testFile).Length) bytes)"

# --- how many documents are there already? -----------------------------------
$jobsBefore = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)
Say "the profile folder holds $($jobsBefore.Count) document(s) already: $(($jobsBefore | ForEach-Object { $_.Name }) -join ', ')"

# --- clear the port so we can see the new file -------------------------------
if (Test-Path $portPath) {
    Say "the port already holds a file, removing it: $((Get-Item $portPath).Length) bytes"
    Remove-Item $portPath -Force -ErrorAction SilentlyContinue
}

# --- is a dialog already waiting? -------------------------------------------
# The PORTPROMPT port makes the driver ask where to save. That dialog belongs to
# another session, so it cannot be closed from here, but it can be seen.
function Get-WaitingDialog {
    try {
        Get-Process -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowTitle -and $_.MainWindowTitle -match "Print|Save|Output" } |
            ForEach-Object { "$($_.ProcessName) '$($_.MainWindowTitle)'" }
    } catch { @() }
}

$dialogsBefore = @(Get-WaitingDialog)
if ($dialogsBefore.Count -gt 0) {
    Say "there are already windows waiting: $($dialogsBefore -join '; ')"
}

# --- print ------------------------------------------------------------------
# Method A: ShellExecute with the verb "printto" and the printer as the argument.
# This is the way Windows itself prints a file to a chosen printer, and it hands the
# file to the driver as a document. It is the closest to "the user double clicks the
# file and picks the printer".
# Method B: the same thing through Explorer, which is the same call but in the shell.
# Method C: a text job through Out-Printer, only to see whether the spooler accepts a
# job for this printer at all.
$printed = $false

# Method A: Word, if the machine has it. A real document, printed to a named printer
#             without any dialog. This is the closest to what a user does.
# Method B: Out-Printer with text. The driver turns the text into a PDF. It always works,
#             and it proves that the port receives a document from the spooler.
# Method C: the printto verb of the shell. On a PDF this opens the PDF application, so
#             it is the last one.
Say "--- method A: Word ---"
try {
    $word = New-Object -ComObject Word.Application
    $word.Visible = $false
    # The printer of the session is set on the application, so the print goes there
    # without a dialog.
    $word.ActivePrinter = $PrinterName
    # The print has to be synchronous, so the script can go on after it.
    try { $word.Options.PrintBackground = $false } catch { }
    $doc = $word.Documents.Add()
    $doc.Content.Text = "rusty-printer S02b test $ProfileId"

    # The paper of a document is a property of the document, not of the application. The
    # Options of the application have no PaperSize, which is what the run said.
    try {
        $doc.PageSetup.PaperSize = $WordPaperSize
        Say "the paper of the document is set to $WordPaperSize"
    } catch {
        Say "the paper of the document could not be set: $($_.Exception.Message)"
    }
    try {
        $doc.PageSetup.Orientation = $(if ($Orientation -eq "landscape") { 1 } else { 0 })
        Say "the orientation of the document is set to $Orientation"
    } catch {
        Say "the orientation of the document could not be set: $($_.Exception.Message)"
    }
    # PrintOut with no argument at all. The arguments of Word are all by reference, and
    # PowerShell cannot pass a bool to them, which is what failed before.
    $doc.PrintOut()
    $doc.Close(0)
    $word.Quit()
    Say "Word printed the document to '$PrinterName'"
    $printed = $true
} catch {
    Say "method A (Word) failed: $($_.Exception.Message)"
    try { $word.Quit() } catch { }
}

if (-not $printed) {
    Say "--- method B: a text job through Out-Printer ---"
    try {
        $job = Start-Process -FilePath "powershell.exe" `
            -ArgumentList @("-NoProfile", "-NonInteractive", "-Command",
                "'rusty-printer S02b test $ProfileId' | Out-Printer -Name '$PrinterName'") `
            -PassThru -WindowStyle Hidden
        Say "the print was started, the process id is $($job.Id)"
        $printed = $true
    } catch {
        Say "method B failed: $($_.Exception.Message)"
    }
}

if (-not $printed) {
    Say "--- method C: the printto verb of the shell ---"
    try {
        Start-Process -FilePath $testFile -Verb printto -ArgumentList "`"$PrinterName`"" -WindowStyle Hidden
        Say "Start-Process was called with the verb 'printto' and the printer '$PrinterName'"
        $printed = $true
    } catch {
        Say "method C failed: $($_.Exception.Message)"
    }
}

# --- the job in the spooler --------------------------------------------------
# The print goes through the shell, so the job can sit in the queue for a moment. The
# job list is watched, so the report says what the spooler did with it.
Say "the jobs in the spooler before the print:"
try {
    $pre = @(Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue)
    foreach ($j in $pre) { Say "  id=$($j.ID) name='$($j.DocumentName)' state=$($j.JobStatus) size=$($j.Size)" }
    if ($pre.Count -eq 0) { Say "  (none)" }
} catch { Say "  Get-PrintJob failed: $($_.Exception.Message)" }

# --- watch the port ---------------------------------------------------------
# The watcher takes the file out of the port within about a second, so the file may show
# up in the port OR already be moved into the job file. Both count as "it arrived".
$watchdog = Start-Job -ScriptBlock { param($s) Start-Sleep -Seconds $s; "fired" } -ArgumentList ($WaitSeconds + 30)
$jobsBeforeCount = $jobsBefore.Count
$seen = $false
$deadline = (Get-Date).AddSeconds($WaitSeconds)

while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500

    $jobsNow = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)
    $inPort = Test-Path $portPath
    # Nothing there yet means the print has not landed. Keep waiting.
    if (-not $inPort -and $jobsNow.Count -le $jobsBeforeCount) { continue }
    if ($inPort) {
        $item = Get-Item $portPath
        Say "the port file appeared: $($item.Length) bytes, last write $($item.LastWriteTime)"
    } else {
        Say "the watcher already moved the document out of the port (the job file is there)"
    }

    # is the spooler still writing it?  an exclusive open fails while it holds the file
    if ($inPort) {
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

        # wait for the size to settle. The first size has to be read, otherwise the loop
        # compares against -1 and never sees a change, and the report says 0 bytes.
        $last = (Get-Item $portPath).Length
        for ($i = 0; $i -lt 25; $i++) {
            Start-Sleep -Milliseconds 200
            try { $now = (Get-Item $portPath).Length } catch { break }
            if ($now -eq $last) { break }
            $last = $now
        }
        Say "the file settled at $last bytes"

        # is it a PDF?
        try {
            $head = [System.IO.File]::ReadAllBytes($portPath)
            $n = [Math]::Min(8, $head.Length)
            if ($n -gt 0) {
                $magic = ($head[0..($n - 1)] | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
                Say "the first bytes are: $magic"
                if ($head.Length -ge 5 -and [System.Text.Encoding]::ASCII.GetString($head, 0, 5) -eq "%PDF-") {
                    Say "it IS a PDF"
                } else {
                    Say "it is NOT a PDF. The driver wrote something else."
                }
            } else {
                Say "the file is empty"
            }
        } catch {
            Say "reading the file failed: $($_.Exception.Message)"
        }
    }

    # The watcher takes the file out of the port, so waiting for the file to be free means
    # waiting for the watcher. The watcher needs about a second, so it is waited for here.
    $waitUntil = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $waitUntil) {
        $jobsNow = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)
        if ($jobsNow.Count -gt $jobsBeforeCount -and -not (Test-Path $portPath)) { break }
        Start-Sleep -Milliseconds 300
    }
    $jobsAfter = @(Get-ChildItem -Path $profileDir -Filter "job-*.pdf" -ErrorAction SilentlyContinue)
    Say "the port file is free again: $(-not (Test-Path $portPath))"
    # The newest document is the one that came with this print.
    $newest = $jobsAfter | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($newest) {
        try {
            $head = [System.IO.File]::ReadAllBytes($newest.FullName)
            $n = [Math]::Min(8, $head.Length)
            if ($n -gt 0) {
                $magic = ($head[0..($n - 1)] | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
                Say "the newest document is $($newest.Name) ($($newest.Length) bytes), first bytes: $magic"
            }
        } catch { Say "the newest document could not be read: $($_.Exception.Message)" }
    }
    Say "the documents of the profile now: $($jobsAfter.Count) (it was $jobsBeforeCount before the print)"
    foreach ($j in $jobsAfter) { Say "  $($j.Name)  $($j.Length) bytes  $($j.LastWriteTime)" }

    $seen = $true
    break
}

if (-not $seen) {
    Say "NOTHING ARRIVED in $WaitSeconds seconds."
    Say "This is the answer to question 1 of S02b: the driver did not write to the file port."
    $dialogsNow = @(Get-WaitingDialog)
    if ($dialogsNow.Count -gt 0) {
        Say "and there ARE windows waiting on the screen: $($dialogsNow -join '; ')"
        Say "that is the PORTPROMPT case: the driver is asking the user where to save the file."
    } else {
        Say "and no window is waiting on the screen."
    }
}

# --- the spooler -------------------------------------------------------------
Start-Sleep -Seconds 3
Say "the jobs in the spooler after the print:"
try {
    $post = @(Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue)
    foreach ($j in $post) { Say "  id=$($j.ID) name='$($j.DocumentName)' state=$($j.JobStatus) size=$($j.Size) submitted=$($j.SubmittedTime)" }
    if ($post.Count -eq 0) { Say "  (none: the job was already handed over to the port, or it was lost)" }
} catch { Say "  Get-PrintJob failed: $($_.Exception.Message)" }
try {
    $jobs = @(Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue)
    if ($jobs.Count -gt 0) {
        foreach ($j in $jobs) {
            Say "the spooler has: id=$($j.ID) name='$($j.DocumentName)' state=$($j.JobStatus) size=$($j.Size) submitted=$($j.SubmittedTime)"
        }
    } else {
        Say "the spooler has no job for '$PrinterName' (the job was already handed over, or it was lost)"
    }
} catch {
    Say "Get-PrintJob failed: $($_.Exception.Message)"
}

# --- the printer itself ------------------------------------------------------
try {
    $p = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
    if ($p) {
        Say "the printer: status=$($p.PrinterStatus) jobcount=$($p.JobCount) workoffline=$($p.WorkOffline)"
    }
} catch { }

try { Stop-Job $watchdog -ErrorAction SilentlyContinue; Remove-Job $watchdog -Force -ErrorAction SilentlyContinue } catch { }

Say "=== done ==="
