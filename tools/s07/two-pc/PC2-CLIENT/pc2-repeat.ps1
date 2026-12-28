# The run of PC2 many times in a row.
#
# One run of the client proves that it works once. A fault that comes and goes, like a
# service that stops by itself, is only seen when the run is done many times. So this runs
# the client a number of times, one after the other, and it says at the end how many of them
# passed.
#
# The PIN is asked for once, and it is used for every turn. The PIN is never written in a
# file.
#
# The result of every turn is in a folder of its own: `result\run-01`, `result\run-02`, and
# so on. The summary is in `result\summary.txt`.

param(
    # The number of the turns. Three is a good number: it shows a fault that happens once
    # in three, and it does not take the whole afternoon.
    [int]$Turns = 3,
    [string]$Address = "",
    [string]$Pin = "",
    [string]$Profile = "",
    [string]$ProfileName = "",
    [string]$Broadcast = "",
    [string]$Server = "kasir",
    [string]$ClientConfig = "",
    [int]$Port = 47631,
    [int]$DiscoveryPort = 47632,
    [string]$PrinterName = "rusty-printer-test",
    [int]$WaitSeconds = 90,
    [int]$TimeoutSeconds = 120,
    # The number of the seconds one turn is given. A turn that never comes back is stopped,
    # and the turn is told that it did not come back. It is more than the time of the
    # steps of a turn put together, because a turn that is only slow must not be stopped.
    [int]$TurnTimeoutSeconds = 600
)

$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$result = Join-Path $here "result"
New-Item -ItemType Directory -Force -Path $result | Out-Null

function Say([string]$Text) {
    Write-Host $Text
}

Say "the run of PC2, $Turns turns in a row."
Say ""

# The PIN is asked for once here, and it is given to every turn. When the PIN is given on
# the command line, it is used as it is.
if (-not $Pin) {
    $secure = Read-Host "the PIN of the server of PC1" -AsSecureString
    $Pin = [System.Net.NetworkCredential]::new("", $secure).Password
}

$summary = @()
$passed = 0
$failed = 0

# Put an argument in the list of the arguments of a turn, and keep it only one time.
#
# PowerShell does not run the body of a script when an argument is given two times. It
# says that the argument is given more than once, and it stops before the first line of
# the script. So a turn that has the same argument two times dies with nothing behind it:
# no folder of the turn, no report, and nothing at all to look at.
#
# The helper takes the argument out of the list first, and then puts it in again. So the
# argument is in the list one time, and the value that is put in is the last one.
function Add-Argument([string[]]$List, [string]$Name, [string]$Value) {
    $new = @()
    for ($i = 0; $i -lt $List.Count; $i++) {
        if ($List[$i] -eq $Name) {
            # The value of the argument is taken out too.
            if ($i + 1 -lt $List.Count -and $List[$i + 1] -notmatch "^-") { $i++ }
            continue
        }
        $new += $List[$i]
    }
    $new += $Name
    $new += $Value
    return ,$new
}

# The summary is written after every turn, and not only at the end of the whole run.
#
# A run of many turns can be cut in the middle, like any other run. When the summary is
# only written at the end, a run that was cut leaves nothing behind, and then a person
# cannot tell which turn was the one that failed. The summary is written after every turn,
# so it always says how far the run got.
function Write-Summary {
    $lines = @()
    $lines += "the summary of $Turns turns"
    foreach ($row in $summary) {
        $lines += "the turn $($row.Turn) is $($row.Verdict)   ($($row.Folder))"
        # The reason is put inside the brackets. A property of an object is not read in a
        # string with a dollar in front of it: `$row.Why` would give the object and the
        # word `.Why` and not the value of the property.
        if ($row.Why) { $lines += "    $($row.Why)" }
    }
    if ($failed -eq 0 -and $summary.Count -gt 0) {
        $lines += "the result is: PASSED ($passed of $Turns turns passed)"
    } else {
        $lines += "the result is: FAILED ($passed of $Turns turns passed, $failed did not)"
    }
    Set-Content -Path (Join-Path $result "summary.txt") -Value $lines -Encoding UTF8

    # The verdict of every turn is also written in one small file in the folder of the run.
    # The folders of the turns are big, and a person does not always send all of them, but
    # this one file is small and it says everything that matters.
    $verdicts = @()
    foreach ($row in $summary) {
        $verdicts += "the turn $($row.Turn) is $($row.Verdict)"
        if ($row.Why) { $verdicts += "    $($row.Why)" }
    }
    Set-Content -Path (Join-Path $result "verdicts.txt") -Value $verdicts -Encoding UTF8
}

for ($turn = 1; $turn -le $Turns; $turn++) {
    $name = "run-{0:d2}" -f $turn
    $folder = Join-Path $result $name

    # The folder of the turn is made before the turn is started, and the time of the start
    # is written in it.
    #
    # A turn that dies in the middle leaves a folder with nothing in it, and then it is
    # not told whether the turn never started or whether it died later. The folder and the
    # time of the start are written by the run itself, before the turn is even started, so
    # a turn that dies at its very first line still leaves a mark.
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    Set-Content -Path (Join-Path $folder "started.txt") -Value @(
        "the turn $turn started at $(Get-Date -Format 'HH:mm:ss')",
        "the folder of the turn is $folder"
    ) -Encoding UTF8

    Say "=========================================================="
    Say "the turn $turn of $Turns. The result is in $folder"
    Say "=========================================================="

    # The arguments of the turn. The PIN is given here and not asked for again, so the
    # person does not have to type it every time.
    $arguments = @(
        "-ResultFolder", $folder,
        "-Pin", $Pin,
        "-Server", $Server,
        "-Port", "$Port",
        "-DiscoveryPort", "$DiscoveryPort",
        "-PrinterName", $PrinterName,
        "-WaitSeconds", "$WaitSeconds",
        "-TimeoutSeconds", "$TimeoutSeconds"
    )
    if ($Address) { $arguments = Add-Argument $arguments "-Address" $Address }
    if ($Profile) { $arguments = Add-Argument $arguments "-Profile" $Profile }
    if ($ProfileName) { $arguments = Add-Argument $arguments "-ProfileName" $ProfileName }
    if ($Broadcast) { $arguments = Add-Argument $arguments "-Broadcast" $Broadcast }
    if ($ClientConfig) { $arguments = Add-Argument $arguments "-ClientConfig" $ClientConfig }

    # After the first turn the file of the configuration is kept, and the address and the
    # profile of the first turn are used. So the person is asked once, and the turns after
    # the first one go straight to the work that is being looked at.
    if ($turn -gt 1) {
        $previous = Join-Path $result ("run-{0:d2}" -f ($turn - 1))
        $infoFile = Join-Path $previous "pc2-info.txt"
        $previousReport = Join-Path $previous "report.txt"

        # The file of the configuration is kept only when the turn before it really paired
        # with the server. When the pairing did not work, the next turn pairs again, because
        # a client that is not paired cannot do anything else.
        $pairedBefore = $false
        if (Test-Path $previousReport) {
            $previousText = Get-Content $previousReport -Raw -ErrorAction SilentlyContinue
            if ($previousText -and $previousText -match "yes\s+the client pairs with the server") {
                $pairedBefore = $true
            }
        }
        if (-not $pairedBefore) {
            Say "the turn before did not pair with the server, so this turn pairs again."
            $Address = ""
            $Profile = ""
        } else {
            $arguments = $arguments + @("-KeepConfig")
        }

        if (Test-Path $infoFile) {
            foreach ($line in (Get-Content $infoFile -ErrorAction SilentlyContinue)) {
                if ($line -match "the address of PC1 is (\S+)") { $Address = $Matches[1] }
                if ($line -match "the id of the profile is (\S+)") { $Profile = $Matches[1] }
            }
            # The argument is put in with the helper, and not with `+`, because the same
            # argument must not be in the list twice.
            #
            # PowerShell does not run the body of the script when an argument is given two
            # times. It says that the argument is given more than once, and it stops before
            # the first line of the script. So the turn dies with nothing behind it: no
            # folder of the turn, no report, and nothing at all to look at.
            if ($Address) { $arguments = Add-Argument $arguments "-Address" $Address }
            if ($Profile) { $arguments = Add-Argument $arguments "-Profile" $Profile }
        }
    }

    # The turn is run in a process of its own, and everything it says is written in a file.
    #
    # A turn can die in the middle, and then there is no report of it. The output of the
    # process is kept anyway, so the last words of the turn are there even when the turn
    # died. Without this, a turn that dies says nothing at all.
    $consoleFile = Join-Path $folder "console.txt"
    $errFile = Join-Path $folder "console.err"

    # The arguments are put together as one string, and every argument that has a space in
    # it is put between quotes.
    #
    # `Start-Process` puts a space between the arguments, and an argument with a space in it
    # would be read as two arguments. The path of the script and the folder of the turn can
    # have a space in it, and then the turn would die at its first line.
    $allArguments = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", (Join-Path $here "pc2.ps1")) + $arguments
    $argumentText = ""
    foreach ($one in $allArguments) {
        if ($one -match "\s") { $argumentText += ' "' + $one + '"' }
        else { $argumentText += " " + $one }
    }

    $process = Start-Process -FilePath "powershell.exe" `
        -ArgumentList $argumentText `
        -RedirectStandardOutput $consoleFile `
        -RedirectStandardError $errFile `
        -PassThru -WindowStyle Hidden

    # The turn is given a time of its own. A turn that never comes back is a turn that
    # never ends, and the run of many turns would never come to its end.
    $gone = $process.WaitForExit($TurnTimeoutSeconds * 1000)
    if (-not $gone) {
        Say "the turn $turn did not come back in $TurnTimeoutSeconds seconds, so it is stopped."
        try { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue } catch { }
        $code = 124
    } else {
        $code = $process.ExitCode
    }
    if ($null -eq $code) { $code = 0 }

    # What the turn said on the screen is shown, so a person sees the turn as it was.
    if (Test-Path $consoleFile) {
        foreach ($line in (Get-Content $consoleFile -ErrorAction SilentlyContinue)) {
            if ($line.Trim()) { Write-Host $line }
        }
    }
    if (Test-Path $errFile) {
        foreach ($line in (Get-Content $errFile -ErrorAction SilentlyContinue)) {
            if ($line.Trim()) { Write-Host "  the turn said: $line" }
        }
    }

    # The verdict of the turn comes from the report of the turn, and not from the code of
    # the exit: the code of the exit of PowerShell is not the verdict of the run.
    $verdict = "FAILED"
    $reportFile = Join-Path $folder "report.txt"
    if (Test-Path $reportFile) {
        $text = Get-Content $reportFile -Raw -ErrorAction SilentlyContinue
        if ($text -and $text -match "the result is: PASSED") { $verdict = "PASSED" }
        # The checks that did not pass are taken out of the report, so the summary says
        # what went wrong and not only that something went wrong.
        # The checks that did not pass are in the part of the report that starts with
        # 'these checks did not pass:', and every one of them is a line that starts with
        # a dash. The checks that were not done at all are in another part, and they are
        # said too, because a check that was skipped is not a check that passed.
        $bad = @()
        $part = ""
        foreach ($raw in ($text -split "`r?`n")) {
            # Every line of the report begins with the time of the day, in brackets. The
            # time is taken away, so the rest of the line can be read.
            $line = $raw -replace "^\[\d\d:\d\d:\d\d\]\s*", ""
            if ($line -match "^these checks did not pass:") { $part = "failed"; continue }
            if ($line -match "^these checks were NOT done at all:") { $part = "missing"; continue }
            # The steps that were skipped are not checks, so the list of the checks that did
            # not pass ends here.
            if ($line -match "^these steps of the run were skipped:") { $part = ""; continue }
            if ($line -match "^the result is:") { $part = ""; continue }
            if ($part -eq "failed" -or $part -eq "missing") {
                if ($line -match "^\s*-\s+(.+?)\s*$") { $bad += $Matches[1] }
            }
        }
        if ($bad.Count -gt 0) {
            Say "the checks that did not pass in the turn $turn :"
            foreach ($nameOfCheck in $bad) { Say "  - $nameOfCheck" }
        }
        $why = ($bad -join "; ")

        # A report without the line 'the result is:' is a report of a turn that died in the
        # middle. The turn came to an end without saying its verdict, and that is told.
        if ($text -notmatch "the result is:") {
            $why = "the turn died in the middle, before it said its verdict"
            $lastLines = @(($text -split "`r?`n") | Where-Object { $_.Trim() } | Select-Object -Last 3)
            if ($lastLines.Count -gt 0) {
                $why = $why + " / the last words of the turn are: " + (($lastLines | ForEach-Object { $_.Trim() }) -join " | ")
            }
        }
    } else {
        Say "there is no report of the turn $turn. The turn did not get to its end."
        # The reason is looked for in the files of the turn. The last words of the turn are
        # in the console, and the time of the start is in the file of the start, so it can
        # be told whether the turn never started or whether it died later.
        $why = "there is no report of the turn, so the turn did not get to its end"
        $startedFile = Join-Path $folder "started.txt"
        if (Test-Path $startedFile) {
            $startedText = (Get-Content $startedFile -Raw -ErrorAction SilentlyContinue)
            if ($startedText) { $why = "the turn started and died in the middle: $($startedText.Trim() -replace "`r?`n", ' / ')" }
        } else {
            $why = "the turn never even started, so it died before its first line"
        }
        # The turn says in the console where it was, when it was in the middle of a step.
        # The step that was being done is looked for in the last words of the turn.
        if (Test-Path $consoleFile) {
            $consoleText = @(Get-Content $consoleFile -ErrorAction SilentlyContinue)
            $stepLine = @($consoleText | Where-Object { $_ -match "^\[[0-9:]+\]\s+the step '" } | Select-Object -Last 1)
            if ($stepLine.Count -gt 0) {
                $why = $why + " / the last step it began was: $($stepLine[0])"
            }
        }
        if ($code -eq 124) {
            $why = "the turn did not come back in $TurnTimeoutSeconds seconds, so it was stopped"
        }
        # The last words of the turn are said out loud, because that is where the reason is.
        if (Test-Path $consoleFile) {
            $consoleText = Get-Content $consoleFile -ErrorAction SilentlyContinue
            $last = @($consoleText | Where-Object { $_.Trim() } | Select-Object -Last 8)
            if ($last.Count -gt 0) {
                Say "the last words of the turn $turn :"
                foreach ($line in $last) { Say "  $line" }
                $why = $why + " / the last words of the turn are in the file 'console.txt'"
            }
        }
        if (Test-Path $errFile) {
            $errText = Get-Content $errFile -Raw -ErrorAction SilentlyContinue
            if ($errText -and $errText.Trim()) {
                Say "the turn said on the error stream :"
                foreach ($line in ($errText -split "`r?`n")) { if ($line.Trim()) { Say "  $line" } }
                $why = $why + " / the error of the turn is in the file 'console.err'"
            }
        }
    }

    if ($verdict -eq "PASSED") { $passed++ } else { $failed++ }
    $summary += [pscustomobject]@{ Turn = $turn; Verdict = $verdict; Folder = $folder; Why = $why }
    Say ""
    Say "the turn $turn is $verdict."
    Say ""

    # The verdict of the turn is written in a file of its own, and it is small. So the
    # verdict of every turn is there even when the folder of the turn is big and a person
    # does not send all of it.
    Set-Content -Path (Join-Path $folder "verdict.txt") -Value @(
        "the turn $turn is $verdict",
        $why,
        "the code of the exit of the turn is $code"
    ) -Encoding UTF8

    # The summary is written after every turn, so a run that is cut in the middle still says
    # how far it got and which turn was the one that did not pass.
    Write-Summary
}

Say "=========================================================="
Say "the summary of $Turns turns"
Say "=========================================================="
foreach ($row in $summary) {
    $mark = "no"
    if ($row.Verdict -eq "PASSED") { $mark = "yes" }
    Say "  $mark  the turn $($row.Turn) is $($row.Verdict)   ($($row.Folder))"
    if ($row.Why) { Say "      $($row.Why)" }
}
Say ""
if ($failed -eq 0) {
    Say "the result is: PASSED ($passed of $Turns turns passed)"
} else {
    Say "the result is: FAILED ($passed of $Turns turns passed, $failed did not)"
}

# The summary is written in a file too, so a person who is not looking at the screen can
# read it later. It was already written after every turn, and it is written again here.
Write-Summary

Say "the summary is in $(Join-Path $result 'summary.txt')"

if ($failed -gt 0) { exit 1 }
exit 0
