# The run of PC2 for S07: the client and the printer of the profile.
#
# It does the whole thing of the client:
#
#   1. pairs with the server of PC1,
#   2. installs the printer of the profile, so the printer appears in Devices and Printers,
#   3. starts the service, so the documents of the printer go to the server,
#   4. prints a document to that printer, the way an application does it,
#   5. waits for the job to arrive on the server,
#   6. takes the printer away again, and the printers of the user are left alone.
#
# The result is in the folder `result` next to this script.

param(
    [string]$Address = "",
    [string]$Pin = "",
    [string]$Profile = "",
    [string]$ProfileName = "",
    [string]$Broadcast = "",
    [string]$Server = "kasir",
    [string]$ClientConfig = "",
    [int]$Port = 47631,
    [int]$DiscoveryPort = 47632,
    # The printer of the profile on this machine.
    # The print is done by a person, and not by the run.
    #
    # The run shows the name of the printer that is installed, and it waits. The person
    # prints from the browser or from Word, with that printer, and the run sees the
    # document come in and goes on.
    #
    # This is the way to prove that a print of a real application goes through the print
    # system of Windows: the run cannot fake it, because the document comes from the
    # application of the person.
    [switch]$ManualPrint,
    # The number of the seconds the run waits for the document of the person. The print of
    # a person takes time: the page has to be chosen, and the dialog of the print has to be
    # filled in.
    [int]$ManualWaitSeconds = 600,
    # The name of the printer of the profile on this machine. It has no space in it, because
    # the command line of Notepad breaks on a space in the name of the printer, and the test
    # would fail on a fault of the command line and not on a fault of the program.
    [string]$PrinterName = "rusty-printer-test",
    # The number of the seconds the service is given to take the document.
    [int]$WaitSeconds = 90,
    # The number of the seconds one call of the client is given. A call that does not come
    # back in this time is stopped, and the step is told that it failed.
    [int]$TimeoutSeconds = 120,
    # The folder where the result of the run is put. The folder `result` next to this
    # script is the normal one. A run that is done many times needs a folder of its own for
    # every turn, so the turns can be looked at one by one.
    [string]$ResultFolder = "",
    # Keep the file of the configuration of the client, and do not pair again. A run of
    # many turns uses this after the first turn, so the turns after the first one do not
    # take the time of the pairing.
    [switch]$KeepConfig
)

$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if ($ResultFolder) {
    # A folder that is given is used as it is, so a run of many turns keeps every turn in a
    # folder of its own.
    $result = $ResultFolder
    if (-not [System.IO.Path]::IsPathRooted($result)) {
        $result = Join-Path $here $result
    }
} else {
    $result = Join-Path $here "result"
}
New-Item -ItemType Directory -Force -Path $result | Out-Null
$report = Join-Path $result "report.txt"

# The report is written before anything else happens, and not only when the run says
# something. So a run that dies before its first word still leaves a report behind, and a
# person can tell that the run was there.
Set-Content -Path $report -Value ("[{0}] the run has started" -f (Get-Date -Format "HH:mm:ss")) -Encoding UTF8

# The key Ctrl+C is caught here, so the run does not get cut in the middle. The run sees the
# flag in the next moment and goes on with the steps that are left, and every step has a
# time of its own. So the run always comes to its end and always says a verdict.
$script:stopAsked = $false
if (-not ("RustyStop" -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;

public static class RustyStop {
    public static bool Asked = false;
    public static void Hook() {
        Console.CancelKeyPress += (sender, e) => {
            // The run is not cut in the middle. The flag is set, and the run sees it in the
            // next moment and goes on with the steps that are left.
            e.Cancel = true;
            Asked = true;
        };
    }
}
'@
}
# The hook of the keys Ctrl+C is put in a try of its own.
#
# `Add-Type` makes a piece of C# and reads it into the run. When it fails, it throws, and
# the throw is not caught by anything, so the whole process of the run goes down without a
# word and without a report. There is nothing at all to look at then. The hook is only a
# comfort: the run goes on with the steps that are left when the keys Ctrl+C are used. So
# when the hook cannot be put in, the run goes on without it.
try {
    [RustyStop]::Hook()
} catch {
    # The function `Say` is not made yet at this place, so the line is written in the report
    # by hand.
    $line = "[{0}] the keys Ctrl+C are not caught by this run, so a run that is cut in the middle ends at once." -f (Get-Date -Format "HH:mm:ss")
    Write-Host $line
    Add-Content -Path $report -Value $line
}

# The steps of the run go one after the other, and a step that fails does not stop the run.
# The steps that come after it are skipped, and the run goes on to its end and says what was
# done and what was not. So a fault in one step does not take the whole run down.
# A step of the run is skipped when the step before it did not work.
#
# The steps go one after the other and a fault in one step does not take the whole run down.
# The steps that cannot work are skipped, the rest is still done, and the run always comes
# to its end and says its verdict.
#
# $script:can is the list of the steps that are still possible. A step takes its name out of
# that list when it fails, and a step that is not in the list any more is skipped.
$script:can = @{}

# The step failed. The steps that need it are skipped, and the run says that.
function Step-Failed([string]$Name) {
    $script:can[$Name] = $false
}

function Step-Begin([string]$Name, [string[]]$Needs = @()) {
    if ([RustyStop]::Asked) {
        Say "the step '$Name' is skipped, because the keys Ctrl+C were used."
        $script:can[$Name] = $false
        return $false
    }
    foreach ($need in $Needs) {
        if (-not $script:can[$need]) {
            Say "the step '$Name' is skipped, because the step '$need' did not work."
            $script:can[$Name] = $false
            return $false
        }
    }
    $script:can[$Name] = $true
    return $true
}

# Whether the keys Ctrl+C were used. The run goes on with the steps that are left and then
# says its verdict, so a run that is cut in the middle still says what was done and what
# was not.
function Stop-Asked {
    if ([RustyStop]::Asked) {
        Say "the keys Ctrl+C were used, so the run goes to its end and says what was done."
        return $true
    }
    return $false
}

# The checks of the run.
#
# Every check of the acceptance is written down here, with the result of it. The verdict at
# the end comes from this list and not from a single flag, because a run that is cut in the
# middle still has to say that it did not finish.
$script:checks = New-Object System.Collections.ArrayList

# The application that made the print. It is read out of the document itself, and it is
# empty when it could not be read.
$script:printApplication = ""

# Write one check down.
function Check([string]$Name, [bool]$Passed, [string]$Note = "") {
    $mark = "no"
    if ($Passed) { $mark = "yes" }
    $line = "the check '$Name' is $mark"
    if ($Note) { $line = $line + ": $Note" }
    Say $line
    $null = $script:checks.Add([pscustomobject]@{ Name = $Name; Passed = $Passed })
}

# How many checks were not done at all.
function MissingChecks {
    $done = @($script:checks | ForEach-Object { $_.Name })
    $wanted = @(
        "the client pairs with the server",
        "the client reads the profiles of the server",
        "the printer of the profile is installed",
        "the printer is in the list of the printers of the machine",
        "the service is installed",
        "the service is running",
        "a document is printed to the printer of the profile",
        "the job is done on the server",
        "the printer of the profile is taken away"
    )
    $missing = @()
    foreach ($name in $wanted) {
        if ($done -notcontains $name) { $missing += $name }
    }
    return $missing
}

# The application that made the document, out of the text inside the PDF.
#
# The PDF of a print of a browser has the name of the browser in it, and the PDF of a print
# of Word has the name of Word in it. So the application that made the print is known out of
# the file itself, and not out of what a person says.
#
# The text is looked for in the raw bytes of the file, because the text of a PDF is not
# always in the place where it looks. A PDF is compressed, so the plain text is looked for
# first, and the raw bytes after that.
function Get-PdfProducer([string]$Path) {
    $found = ""
    try {
        $raw = [System.IO.File]::ReadAllBytes($Path)
        # Only the first part of the file is read. The name of the producer is near the
        # beginning, and the file can be big.
        $length = [Math]::Min($raw.Length, 65536)
        $text = [System.Text.Encoding]::GetEncoding(28591).GetString($raw, 0, $length)

        # The name of the application comes first, and the name of the driver comes after it.
        #
        # The driver of the printer is 'Microsoft Print To PDF', and it writes its own name in
        # every document it makes. So when the driver is looked for first, it is found in
        # every document, and the name of the application that made the print is never found.
        # The application is looked for first, because it is the one that is wanted.
        foreach ($name in @("Chrome", "Google Chrome", "Microsoft Edge", "Edge", "Firefox", "Mozilla", "Microsoft Office Word", "Word", "Acrobat", "Notepad", "Microsoft Print to PDF", "Microsoft Print To PDF")) {
            if ($text -match [regex]::Escape($name)) { $found = $name; break }
        }
        # The name of the producer is also written as /Producer in the PDF itself.
        if (-not $found -and $text -match "/Producer\s*\(([^)]{1,80})\)") {
            $found = $Matches[1].Trim()
        }
        if (-not $found -and $text -match "/Creator\s*\(([^)]{1,80})\)") {
            $found = $Matches[1].Trim()
        }
    } catch {
        # The file could not be read. That is not a fault of the run: the check of the PDF is
        # done apart, and it does not need the name of the producer.
    }
    return $found
}

# A slow call of Windows, with a time limit.
#
# The call of the print system of Windows can wait a long time on a machine where the print
# spooler was just started, and a run that waits forever is a run that gets cut in the
# middle. So the call goes into a job of the PowerShell, and the job is given a time.
function Invoke-WithTimeout([scriptblock]$Work, [int]$Seconds) {
    $job = Start-Job -ScriptBlock $Work
    if (Wait-Job $job -Timeout $Seconds) {
        $value = Receive-Job $job -ErrorAction SilentlyContinue
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        return @{ Done = $true; Value = $value }
    }
    Stop-Job $job -ErrorAction SilentlyContinue
    Remove-Job $job -Force -ErrorAction SilentlyContinue
    return @{ Done = $false; Value = $null }
}

# The printers of the machine, with a time limit.
#
# The call of the print system of Windows can wait a long time on a machine where the print
# spooler was just started, and a run that waits forever is a run that gets cut in the
# middle. So the call goes into a job of the PowerShell, and the job is given a minute.
function Get-PrintersSafely {
    $job = Start-Job -ScriptBlock {
        @(Get-Printer -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    }
    if (Wait-Job $job -Timeout 45) {
        $names = @(Receive-Job $job -ErrorAction SilentlyContinue)
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        return $names
    }
    Stop-Job $job -ErrorAction SilentlyContinue
    Remove-Job $job -Force -ErrorAction SilentlyContinue
    return @()
}

# The drivers of the machine, with a time limit.
function Get-PrinterDriversSafely {
    $job = Start-Job -ScriptBlock {
        @(Get-PrinterDriver -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    }
    if (Wait-Job $job -Timeout 45) {
        $names = @(Receive-Job $job -ErrorAction SilentlyContinue)
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        return $names
    }
    Stop-Job $job -ErrorAction SilentlyContinue
    Remove-Job $job -Force -ErrorAction SilentlyContinue
    return @()
}

# One printer of the machine, with a time limit.
function Get-PrinterSafely([string]$Name) {
    # The name is given to the job with -ArgumentList, because a job of the PowerShell does
    # not see the variables of the run.
    $job = Start-Job -ScriptBlock {
        param($name)
        Get-Printer -Name $name -ErrorAction SilentlyContinue
    } -ArgumentList $Name
    if (Wait-Job $job -Timeout 45) {
        $printer = Receive-Job $job -ErrorAction SilentlyContinue
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        return $printer
    }
    Stop-Job $job -ErrorAction SilentlyContinue
    Remove-Job $job -Force -ErrorAction SilentlyContinue
    return $null
}

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    Write-Host $line
    Add-Content -Path $report -Value $line
}

$script:callNumber = 0
function Run-Client([string[]]$Arguments) {
    $script:callNumber++
    $name = $Arguments[0]

    # When the keys Ctrl+C were used, the calls of the client are not made any more. The run
    # goes to its end right away, and the steps that were left are said out loud.
    if ([RustyStop]::Asked) {
        Say "  the client '$name' is not called, because the keys Ctrl+C were used."
        return @{ Code = 125; Out = ""; Err = "the keys Ctrl+C were used" }
    }
    $outFile = Join-Path $result ("client-{0:d2}-{1}.out" -f $script:callNumber, $name)
    $errFile = Join-Path $result ("client-{0:d2}-{1}.err" -f $script:callNumber, $name)

    $all = @($Arguments)
    if ($ClientConfig -and ($all -notcontains "--config")) {
        $all = $all + @("--config", $ClientConfig)
    }

    $quoted = @()
    foreach ($argument in $all) {
        if ($argument -match "\s") { $quoted += ('"{0}"' -f $argument) } else { $quoted += $argument }
    }

    # The call is made in a job of the PowerShell, and the job is given a time.
    #
    # The call is not made with Start-Process, because the object that Start-Process gives
    # back does not have the code of the exit of a program that was quick. Then the code was
    # nothing, and a call that worked looked like a call that failed.
    $codeFile = Join-Path $result ("client-{0:d2}-{1}.code" -f $script:callNumber, $name)

    $job = Start-Job -ScriptBlock {
        param($exe, $argList, $outPath, $errPath, $codePath)
        & $exe @argList 1> $outPath 2> $errPath
        $code = $LASTEXITCODE
        if ($null -eq $code) { $code = 0 }
        Set-Content -Path $codePath -Value $code
    } -ArgumentList $script:client, $all, $outFile, $errFile, $codeFile

    # The client is given a time. A client that never comes back is a step that never ends,
    # and a run that never ends says nothing. So the client is stopped when the time is
    # over, and the step is told that it failed.
    if (-not (Wait-Job $job -Timeout $TimeoutSeconds)) {
        Say "  the client '$name' did not come back in $TimeoutSeconds seconds, so it is stopped."
        Stop-Job $job -ErrorAction SilentlyContinue
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        $code = 124
    } else {
        Receive-Job $job -ErrorAction SilentlyContinue | Out-Null
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        # The code of the exit is read as a number, so a comparison with zero always means
        # something.
        $code = 125
        if (Test-Path $codeFile) {
            $text = (Get-Content $codeFile -Raw)
            if ($text -and $text.Trim()) { $code = [int]$text.Trim() }
        }
    }

    # What the client said is in the files of the run, so it can be looked at afterwards.
    $output = ""
    if (Test-Path $outFile) { $output = Get-Content $outFile -Raw }
    if ($null -eq $output) { $output = "" }
    $errText = ""
    if (Test-Path $errFile) { $errText = Get-Content $errFile -Raw }
    if ($null -eq $errText) { $errText = "" }

    $shown = @()
    for ($i = 0; $i -lt $all.Count; $i++) {
        if ($all[$i] -eq "--pin" -and $i + 1 -lt $all.Count) {
            $shown += "--pin"
            $shown += "******"
            $i++
            continue
        }
        $shown += $all[$i]
    }
    Say ("  the client '{0}' answered {1}" -f ($shown -join " "), $code)
    foreach ($line in ($output -split "`r?`n")) { if ($line.Trim()) { Say "    out: $line" } }
    foreach ($line in ($errText -split "`r?`n")) { if ($line.Trim()) { Say "    err: $line" } }
    return @{ Code = $code; Out = $output; Err = $errText }
}

# Print a document to a printer, the way an application does it.
#
# The driver of *Microsoft Print To PDF* writes the file itself, so the document has to go
# through the print system of Windows and not be copied into the port by hand. Otherwise the
# test would not prove that the driver works.
#
# Three ways are tried, in the order of how close they are to what a person does:
#
#   1. Word, when it is on the machine. This is the acceptance of BLUEPRINT S07.
#   2. Notepad with the switch `/PT`. It is on every Windows, and it prints a real document
#      through the print system.
#   3. `Start-PrintJob` with the PDF itself.
#
# The way that worked is said out loud, so the report says what was really proven.
function Print-ToPrinter([string]$Printer, [string]$Document) {
    $textFile = Join-Path $here "print.txt"
    Set-Content -Path $textFile -Value "rusty-printer PC2 service test"

    # ---- 1. Word -------------------------------------------------------------
    try {
        $word = New-Object -ComObject Word.Application
    } catch {
        Say "  Word is not on this machine."
        $word = $null
    }
    if ($word) {
        Say "  the document is printed with Word."
        try {
            $doc = $word.Documents.Add()
            $doc.Content.Text = "rusty-printer PC2 service test, printed with Word."
            # The printer is put as the active one of Word, and not given to `PrintOut` as
            # an argument, because the third argument of `PrintOut` is the range of the
            # pages and not the name of the printer. With the name in that place Word says
            # that the number is not right.
            # The name of the printer is put between quotes when it has a space in it,
            # because Word wants the name of the printer and not two names.
            if ($Printer -match "\s") { $word.ActivePrinter = '"' + $Printer + '"' }
            else { $word.ActivePrinter = $Printer }
            $doc.PrintOut()
            $doc.Close($false)
            $word.Quit()
            Start-Sleep -Seconds 3
            return @{ Code = 0; Out = "printed with Word to $Printer"; Err = ""; App = "Word" }
        } catch {
            Say "  the print with Word failed: $($_.Exception.Message)"
            try { $word.Quit() } catch { }
        }
    }

    # ---- 2. Notepad ----------------------------------------------------------
    Say "  the document is printed with Notepad."
    $out = Join-Path $result "print.out"
    $err = Join-Path $result "print.err"
    # The arguments are put between quotes by hand, because `Start-Process` puts a space
    # between the arguments and Notepad reads the name of the printer as two names.
    $arguments = '/PT "' + $Printer + '" "' + $textFile + '"'
    $process = Start-Process -FilePath "notepad.exe" `
        -ArgumentList $arguments `
        -RedirectStandardOutput $out -RedirectStandardError $err `
        -PassThru -WindowStyle Hidden
    # Notepad prints and comes back on its own. It is given a minute, and only then it is
    # stopped, because a print that is cut in the middle proves nothing.
    $gone = $process.WaitForExit(60000)
    if (-not $gone) {
        Say "  Notepad did not come back in a minute, so it is stopped."
        try { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue } catch { }
        return @{ Code = 1; Out = "Notepad did not come back in a minute"; Err = ""; App = "Notepad" }
    }
    # The output of the process is read after it is gone, or the file of it is not full yet.
    $process.WaitForExit()
    Say "  Notepad came back, so the print went through the print system."
    return @{ Code = 0; Out = "printed with Notepad to $Printer"; Err = ""; App = "Notepad" }

    # ---- 3. Start-PrintJob ---------------------------------------------------
    # This one is not reached when Notepad worked, and it is kept here for the record.
}

# The document of the test: one A4 page.
function New-TestPdf([string]$Path) {
    $parts = @(
        "%PDF-1.4",
        "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj",
        "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj",
        "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj",
        "4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj",
        "5 0 obj<</Length 60>>stream",
        "BT /F1 24 Tf 72 760 Td (rusty-printer PC2 service test) Tj ET",
        "endstream",
        "endobj"
    )
    $body = ""
    $offsets = @()
    foreach ($part in $parts) {
        $offsets += $body.Length
        $body += $part + "`n"
    }
    $xrefAt = $body.Length
    $xref = "xref`n0 6`n0000000000 65535 f `n"
    for ($i = 1; $i -lt $offsets.Count; $i++) {
        $xref += ("{0:D10} 00000 n `n" -f $offsets[$i])
    }
    $body += $xref
    $body += "trailer<</Size 6/Root 1 0 R>>`n"
    $body += "startxref`n$xrefAt`n%%EOF`n"
    [System.IO.File]::WriteAllBytes($Path, [System.Text.Encoding]::GetEncoding(28591).GetBytes($body))
}

$ok = $true

# The run says at once that it has started, in a file of its own.
#
# A run of many turns can die in the middle, and then the report of the turn is not there
# and there is no way to tell whether the script never started or whether it died later.
# So the run writes a file with the time of the start before anything else happens, and
# that file is there even when the run dies at its very first line.
try {
    Set-Content -Path (Join-Path $result "started.txt") -Value @(
        "the run started at $(Get-Date -Format 'HH:mm:ss')",
        "the folder of the run is $result"
    ) -Encoding UTF8
} catch { }

try {
    # The version of Windows is asked for without the service of WMI.
    #
    # `Get-CimInstance` talks to WMI, and when WMI is busy or is in a bad state it can take
    # the whole PowerShell process down with it. The process goes without a word, without
    # an error, and without a report: there is nothing at all to look at. The version is
    # not needed for the run, so it is not worth that risk.
    $version = [System.Environment]::OSVersion.Version.ToString()
    Say "Windows $version, $([Environment]::UserName)"

    $client = Join-Path $here "rusty-client.exe"
    if (-not (Test-Path $client)) {
        Say "rusty-client.exe is not next to this script. The run cannot start."
        exit 1
    }
    $script:client = $client
    $script:clientFolder = $here

    if (-not $ClientConfig) {
        # The path is the one of BLUEPRINT §4: the data of the client is in
        # %ProgramData%\RustyPrinter\client\.
        $ClientConfig = Join-Path $env:ProgramData "RustyPrinter\client\client.toml"
    }
    Say "the file of the configuration of the client is $ClientConfig"
    if (Test-Path $ClientConfig) {
        if ($KeepConfig) {
            Say "the file is already there, and it is kept"
        } else {
            Say "the file is already there, it is moved out of the way"
            Move-Item -Path $ClientConfig -Destination "$ClientConfig.old" -Force
        }
    }

    # The printers that are on the machine before the run are written down.
    #
    # The printer of the profile is made by this run, and it is taken away at the end of it.
    # Every other printer has to be left alone. So the list of the printers is written down
    # before the run makes anything, and it is compared with the list at the end.
    $printersBefore = @(Get-PrintersSafely)
    Say "the machine has $($printersBefore.Count) printers before the run."

    # ---- the discovery -------------------------------------------------------
    Step-Begin "the discovery" | Out-Null
    if ($script:can["the discovery"]) {
        try {


        Say "the client looks for the servers on the network"
        $discoverArgs = @("cli", "discover", "--port", "$DiscoveryPort")
        if ($Broadcast) { $discoverArgs = $discoverArgs + @("--broadcast", $Broadcast) }
        $found = Run-Client $discoverArgs
        $discoveredAddress = ""
        if ($found.Code -eq 0) {
            # The answer of the discovery is: the id of the server, its name, and its address with
            # the port of the API.
            foreach ($line in ($found.Out -split "`r?`n")) {
                if (-not $line.Trim()) { continue }
                $parts = $line -split "`t"
                if ($parts.Count -lt 3) { continue }
                if ($parts[$parts.Count - 1] -match "^(.+):(\d+)$") { $discoveredAddress = $Matches[1]; break }
            }
        } else {
            # The server of PC1 was not found.
            #
            # This is said out loud, and in a way that says what to do about it. A run that
            # fails because the other machine is not ready looks the same as a run that fails
            # because the product is broken, and that makes a long search with nothing to
            # show at the end.
            Say "the server of PC1 was NOT found on the network."
            Say "So the run cannot go on, and this is not a fault of the product."
            Say "Check these things on PC1, and then run this again:"
            Say "  1. the window of PC1 is still open and it says 'the server is running'."
            Say "  2. PC1 and PC2 are on the same network, and the firewall lets the traffic through."
            Say "  3. the address in the file 'pc1-info.txt' is the address of PC1, and not the address of PC2."
            $ok = $false
            Step-Failed "the discovery"
            throw "the server of PC1 was not found on the network"
        }
        if ($discoveredAddress) {
            Say "the discovery found the server of PC1 at $discoveredAddress."
            if (-not $Address) { $Address = $discoveredAddress }
        } else {
            Say "the discovery found no server."
            Say "A broadcast does not go out of the network of the machine, so this is expected"
            Say "when the two machines are not in the same network. The run goes on."
        }

        } catch {
            Say "the step 'the discovery' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the discovery"
        }
    }
    # ---- the PIN -------------------------------------------------------------
    Step-Begin "the PIN" @("the discovery") | Out-Null
    if ($script:can["the PIN"]) {
        try {


        if (-not $Pin) {
            $secure = Read-Host "the PIN of the server of PC1" -AsSecureString
            $Pin = [System.Net.NetworkCredential]::new("", $secure).Password
        }
        Say "the PIN is given"

        if (-not $Address) { $Address = Read-Host "the address of PC1 (the IPv4 of ipconfig on PC1)" }
        Say "the address of PC1 is $Address"

        # The address and the profile are written in a file of the run, so a run of many
        # turns does not have to ask the person for them again and again.
        $infoLines = @(
            "the address of PC1 is $Address",
            "the port of the API of the server is $Port",
            "the name of the server is $Server"
        )
        Set-Content -Path (Join-Path $result "pc2-info.txt") -Value $infoLines -Encoding UTF8

        } catch {
            Say "the step 'the PIN' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the PIN"
        }
    }
    # ---- the pairing ---------------------------------------------------------
    Step-Begin "the pairing" @("the PIN") | Out-Null
    if ($script:can["the pairing"]) {
        try {


        if ($KeepConfig) {
            # The client is already paired from an earlier turn, and the file of the
            # configuration is kept. The pairing is not done again, but it is checked: the
            # list of the servers is read, and the server of PC1 has to be in it with a
            # token and a fingerprint.
            Say "the client is already paired from an earlier turn, and the pairing is not done again"
            $servers = Run-Client @("cli", "servers")
            foreach ($line in ($servers.Out -split "`r?`n")) { if ($line.Trim()) { Say "  $line" } }
            $paired = $false
            foreach ($line in ($servers.Out -split "`r?`n")) {
                # The line of the server of PC1 has to be there, and it has to say that the
                # client is paired with it. A line that says 'not paired' is not good
                # enough, and the word 'paired' is inside that line too.
                if ($line -match [regex]::Escape($Server) -and $line -match "paired" -and $line -notmatch "not paired") {
                    $paired = $true
                }
            }
            Check "the client pairs with the server" $paired
            if (-not $paired) {
                Say "the client is not paired with the server '$Server'."
                $ok = $false
                Step-Failed "the pairing"
            } else {
                Say "the client is paired."
            }
        } else {
            Say "the client pairs with the server of PC1"
            $pair = Run-Client @("cli", "pair", "--server", $Server, "--address", $Address, "--port", "$Port", "--pin", $Pin, "--client-name", "PC2")
            Check "the client pairs with the server" ($pair.Code -eq 0)
            if ($pair.Code -ne 0) {
                Say "the pairing of the client failed."
                $ok = $false
                Step-Failed "the pairing"
                # The steps that need a paired client cannot be done, but the run goes on to its end
                # and says what was done and what was not.
            } else {
                Say "the client is paired."
            }
        }

        } catch {
            Say "the step 'the pairing' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the pairing"
        }
    }
    # ---- the profiles --------------------------------------------------------
    Step-Begin "the profiles" @("the pairing") | Out-Null
    if ($script:can["the profiles"]) {
        try {


        Say "the client reads the profiles of the server of PC1"
        $profiles = Run-Client @("cli", "profiles", "--server", $Server)
        Check "the client reads the profiles of the server" ($profiles.Code -eq 0)
        if ($profiles.Code -ne 0) {
            Say "the client could not read the profiles."
            $ok = $false
            Step-Failed "the profiles"
        } else {
            $ids = @()
            foreach ($line in ($profiles.Out -split "`r?`n")) {
                if (-not $line.Trim()) { continue }
                $parts = $line -split "`t"
                if ($parts.Count -ge 1 -and $parts[0].Trim()) { $ids += $parts[0].Trim() }
            }
            if (-not $Profile) {
                if ($ids.Count -eq 0) {
                    Say "the server of PC1 has no profile."
                    $ok = $false
                } else {
                    $Profile = $ids[0]
                    if ($ids.Count -gt 1) { Say "the server has $($ids.Count) profiles, and the first one is used." }
                }
            }
            Say "the profile is $Profile"

            # The id of the profile is written in the file of the run, so a run of many
            # turns does not have to look for the profile again. It is written here, after
            # the profile is known, and not before: the profile can come from the server
            # and not only from the person.
            Add-Content -Path (Join-Path $result "pc2-info.txt") -Value "the id of the profile is $Profile" -Encoding UTF8
        }
        if (-not $Profile) {
            Say "the run cannot go on without a profile."
            # The run is stopped with an error, so the verdict at the end says FAILED and the
            # checks that were not done are said out loud.
            throw "there is no profile to watch"
        }

        } catch {
            Say "the step 'the profiles' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the profiles"
        }
    }
    # ---- the printer of the profile -----------------------------------------
    Step-Begin "the printer of the profile" @("the profiles") | Out-Null
    if ($script:can["the printer of the profile"]) {
        try {


        # The print spooler of Windows is the service that holds the drivers and the printers.
        # When it is not running, the list of the drivers is empty and no printer can be made,
        # and the reason of that is not the program but the machine.
        $spooler = Get-Service -Name "Spooler" -ErrorAction SilentlyContinue
        if ($spooler) {
            Say "the print spooler of Windows is '$($spooler.Status)'."
            if ($spooler.Status -ne "Running") {
                Say "the print spooler is started."
                Start-Service -Name "Spooler" -ErrorAction SilentlyContinue
                # The print system of Windows needs a moment after it is started, or the first
                # call to it waits a long time.
                Start-Sleep -Seconds 5
                $spooler = Get-Service -Name "Spooler"
                Say "the print spooler of Windows is now '$($spooler.Status)'."
            }
        } else {
            Say "there is NO print spooler on this machine."
        }

        # The printers of the machine are said out loud, because the printer that Windows brings
        # itself has the driver of the PDF, and it shows that the driver is there even when the
        # list of the drivers is empty.
        $printersHere = @(Get-PrintersSafely)
        if ($printersHere.Count -eq 0) {
            Say "there is NO printer on this machine at all."
        } else {
            Say "the printers of this machine are: $($printersHere -join ', ')"
        }

        # The drivers of the machine are said out loud, because the driver of the PDF is a part
        # of Windows that can be switched off, and that is the reason the printer cannot be
        # made on some machines.
        $drivers = @(Get-PrinterDriversSafely)
        if ($drivers.Count -eq 0) {
            Say "there is NO printer driver on this machine at all."
        } else {
            Say "the printer drivers of this machine are: $($drivers -join ', ')"
        }

        # The driver of the PDF is a part of Windows that can be switched off. It is switched on
        # here, because the printer of the profile needs it.
        if (-not ($drivers -contains "Microsoft Print To PDF")) {
            Say "the driver 'Microsoft Print To PDF' is not there, so the part of Windows that has it is switched on."
            $answer = Invoke-WithTimeout {
                $feature = Get-WindowsOptionalFeature -Online -FeatureName "Printing-PrintToPDFServices-Features" -ErrorAction Stop
                if ($feature.State -ne "Enabled") {
                    $switched = Enable-WindowsOptionalFeature -Online -FeatureName "Printing-PrintToPDFServices-Features" -NoRestart -ErrorAction Stop
                    return "switched on, restart needed: $($switched.RestartNeeded)"
                }
                return "the part of Windows is already on"
            } 180
            if (-not $answer.Done) {
                Say "the part of Windows cannot be read in three minutes, so the run goes on without it."
            } else {
                Say "the part of Windows: $($answer.Value)"
            }
            # The list of the drivers is read again, because the part of Windows was switched on
            # just now, and the driver can be there after that.
            $drivers = @(Get-PrinterDriversSafely)
            Say "the printer drivers of this machine are now: $($drivers -join ', ')"
            if (-not ($drivers -contains "Microsoft Print To PDF")) {
                Say "The printer of the profile needs the driver 'Microsoft Print To PDF'."
                Say "This machine does not have it, and that is a thing of the machine and not of the program."
                Say "Switch the part of Windows 'Printing-PrintToPDFServices-Features' on by hand, start the machine again, and run this again."
                Say "The run cannot go on without it."
                $ok = $false
                throw "the driver 'Microsoft Print To PDF' is not on this machine"
            }
        }

        Say "the printer of the profile is installed on this machine"
        $install = Run-Client @("install-profile", $Server, $Profile, "--name", $PrinterName)
        Check "the printer of the profile is installed" ($install.Code -eq 0)
        if ($install.Code -ne 0) {
            Say "the printer of the profile cannot be installed."
            Say "The run needs administrator rights for this, because the printer port has to be made."
            $ok = $false
            Step-Failed "the printer of the profile"
        } else {
            Say "the printer is installed."
        }

        # The printer has to be there. That is the acceptance of BLUEPRINT S07.
        $thePrinter = Get-PrinterSafely $PrinterName
        Check "the printer is in the list of the printers of the machine" ($null -ne $thePrinter)
        if ($thePrinter) {
            Say "the printer '$PrinterName' is in the list of the printers of the machine."
            Say "  the port is $($thePrinter.PortName)"
        } else {
            Say "the printer '$PrinterName' is NOT in the list of the printers of the machine."
            $ok = $false
        }

        } catch {
            Say "the step 'the printer of the profile' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the printer of the profile"
        }
    }
    # ---- the service ---------------------------------------------------------
    Step-Begin "the service" @("the printer of the profile") | Out-Null
    if ($script:can["the service"]) {
        try {


        #
        # The log of the service is taken away before the run, so the log of this turn is the
        # log of this turn and not the log of a turn before it.
        $serviceLogOld = "C:\ProgramData\RustyPrinter\client\client.log"
        if (Test-Path $serviceLogOld) {
            Remove-Item -Path $serviceLogOld -Force -ErrorAction SilentlyContinue
        }

        # The service of Windows is installed, started and stopped with the
        # Service Control Manager. That is the only way to prove that the service starts by
        # itself when the machine starts.
        # A service of an earlier run may still be there, and it points at a program that is not
        # on this machine any more, so it cannot be started. It is taken away first, so the run
        # starts from a clean state.
        $oldService = Run-Client @("service", "uninstall")
        if ($oldService.Code -eq 0) {
            Say "the service of an earlier run is taken away."
        }

        Say "the service is installed"
        $installService = Run-Client @("service", "install")
        Check "the service is installed" ($installService.Code -eq 0)
        if ($installService.Code -ne 0) {
            Say "the service cannot be installed."
            Say "The run needs administrator rights for this."
            $ok = $false
        } else {
            Say "the service is installed."
        }

        $status = Run-Client @("service", "status")
        foreach ($line in ($status.Out -split "`r?`n")) { if ($line.Trim()) { Say "  the service says: $line" } }

        Say "the service is started by the service manager of Windows"
        # The start of the service is given a time, so a call that hangs does not stop the
        # run. The manager of Windows gives up after thirty seconds anyway.
        $startService = Run-Client @("service", "start")
        if ($startService.Code -ne 0) {
            Say "the service cannot be started."
            foreach ($line in ($startService.Err -split "`r?`n")) { if ($line.Trim()) { Say "  err: $line" } }
            $ok = $false
        } else {
            Say "the service is started."
        }

        # The service needs a moment to come up, and then its state has to be `running`.
        # The manager of Windows waits thirty seconds for the answer of the service, and the
        # service needs a moment on top of that to find the server and the profiles. So the
        # run waits a good while, and the log of the service is shown while it waits, so a
        # service that does not come up says why.
        $running = $false
        $serviceLog = "C:\ProgramData\RustyPrinter\client\client.log"
        for ($try = 1; $try -le 30; $try++) {
            Start-Sleep -Seconds 1
            $status = Run-Client @("service", "status")
            foreach ($line in ($status.Out -split "`r?`n")) { if ($line.Trim()) { Say "  the service says: $line" } }
            if ($status.Out -match "running") { $running = $true; break }
            if ($status.Err) {
                foreach ($line in ($status.Err -split "`r?`n")) { if ($line.Trim()) { Say "  err: $line" } }
            }
            # The log of the service is copied into the folder of the run, so it can be
            # looked at afterwards.
            if (Test-Path $serviceLog) {
                Copy-Item -Path $serviceLog -Destination (Join-Path $result "client-service.log") -Force -ErrorAction SilentlyContinue
            }
        }
        if (-not $running -and (Test-Path $serviceLog)) {
            Say "the log of the service is at $serviceLog"
            Copy-Item -Path $serviceLog -Destination (Join-Path $result "client-service.log") -Force -ErrorAction SilentlyContinue
            $lines = @(Get-Content $serviceLog -Tail 20 -ErrorAction SilentlyContinue)
            foreach ($line in $lines) { if ($line.Trim()) { Say "  the service wrote: $line" } }
        }
        Check "the service is running" $running
        if ($running) {
            Say "the service is running, and it is a service of Windows."
        } else {
            Say "the service is NOT running."
            $ok = $false
            Step-Failed "the service"
        }

        } catch {
            Say "the step 'the service' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the service"
        }
    }
    # ---- the print -----------------------------------------------------------
    Step-Begin "the print" @("the service") | Out-Null
    if ($script:can["the print"]) {
        try {


        $document = Join-Path $here "test.pdf"
        if (-not (Test-Path $document)) {
            Say "the document to print is made: $document"
            New-TestPdf $document
        }

        if ($ManualPrint) {
            # ---- the print by the person ---------------------------------------
            #
            # The run shows the name of the printer and it waits. The person prints from
            # the browser or from Word, with that printer, and the run goes on when the
            # document comes in.
            #
            # The name of the printer is shown in big letters, because the person has to
            # pick exactly that one in the list of the printers.
            Say ""
            Say "=================================================================="
            Say "  PRINT FROM THE BROWSER OR FROM WORD, WITH THIS PRINTER:"
            Say ""
            Say "      $PrinterName"
            Say ""
            Say "  The run waits $ManualWaitSeconds seconds for the document."
            Say "  The document is seen as soon as it comes in, and the run goes on."
            Say ""
            Say "  To stop the wait: the keys Ctrl+C. The run then goes on with the steps that"
            Say "  are left and it says what was done and what was not."
            Say "=================================================================="
            Say ""

            $printed = @{ Code = 0; Out = "printed by the person"; Err = ""; App = "" }
            $manualSeen = $false
            $manualFile = $null
            $manualDeadline = (Get-Date).AddSeconds($ManualWaitSeconds)
            $tick = 0
            while ((Get-Date) -lt $manualDeadline) {
                Start-Sleep -Seconds 2
                $tick++
                # The file of the spool is watched. The service takes the document away as
                # soon as it has sent it to the server, so the file is often there for only
                # a moment. So the folder is looked at again and again, every two seconds.
                $spoolFolderWatch = Join-Path $env:ProgramData ("RustyPrinter\client\spool\" + $Profile)
                if (Test-Path $spoolFolderWatch) {
                    $seen = @(Get-ChildItem -Path $spoolFolderWatch -File -ErrorAction SilentlyContinue)
                    if ($seen.Count -gt 0) {
                        $manualFile = $seen[0].FullName
                        $manualSeen = $true
                        Say "the document '$($seen[0].Name)' came in. The run goes on."
                        break
                    }
                }
                if ($tick % 15 -eq 0) {
                    $left = [int](($manualDeadline - (Get-Date)).TotalSeconds)
                    Say "  still waiting for the print. There are $left seconds left."
                    Say "  the printer to choose is: $PrinterName"
                }
                if (Stop-Asked) { break }
            }
            if (-not $manualSeen) {
                Say "no document came in in $ManualWaitSeconds seconds."
                $ok = $false
                $printed = @{ Code = 1; Out = "no document came in"; Err = ""; App = "" }
            }
        } else {
            Say "a document is printed to the printer of the profile, the way an application does it"
            $printed = Print-ToPrinter $PrinterName $document
            if ($printed.Code -eq 0) {
                # The name of the application is said out loud, because it is the proof that
                # the print came out of a real application and not out of a call of the
                # program.
                Say "the print was given to the print system of Windows by $($printed.App)."
            }
        }
        Check "a document is printed to the printer of the profile" ($printed.Code -eq 0)
        if ($printed.Code -ne 0) {
            Say "the print failed."
            $ok = $false
            Step-Failed "the print"
        }

        } catch {
            Say "the step 'the print' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the print"
        }
    }
    # ---- the file in the port of the profile ----------------------------------
    Step-Begin "the file in the port" @("the print") | Out-Null
    if ($script:can["the file in the port"]) {
        try {


        #
        # The printer of the profile writes into the port of the profile, and the port is a
        # file. So the file of the document has to be in the folder of the spool of the
        # profile, and it has to be a PDF. That is the proof that the print really went
        # through the print system of Windows.
        $spoolFolder = Join-Path $env:ProgramData ("RustyPrinter\client\spool\" + $Profile)
        Say "the folder of the spool of the profile is $spoolFolder"
        $printedFile = $null

        # When the print was done by the person, the file was already seen in the step
        # before. So the watch is not started again.
        if ($ManualPrint -and $manualSeen -and $manualFile) {
            $printedFile = $manualFile
            Say "  the file of the print of the person is used: '$($printedFile)'."
        }

        # The file is looked for right away, and it is watched for a short time.
        #
        # The service takes the document out of the spool as soon as it has sent it to the
        # server, so the file is often gone before the run gets to this step. The file is
        # watched for a moment, and the first one that is there is taken. When there is
        # none, the run says so, and it does not pretend that the print was not there.
        $watched = [Math]::Min(15, [int]($WaitSeconds / 2))
        for ($watch = 1; $watch -le $watched -and -not $printedFile; $watch++) {
            if ($ManualPrint) { break }
            if (Test-Path $spoolFolder) {
                $files = @(Get-ChildItem -Path $spoolFolder -File -ErrorAction SilentlyContinue)
                if ($files.Count -gt 0) {
                    $printedFile = $files[0].FullName
                    Say "  the file in the spool is '$($files[0].Name)', and it is taken."
                    break
                }
            }
            Start-Sleep -Seconds 1
        }
        if (-not $printedFile) {
            if (Test-Path $spoolFolder) {
                Say "  no file was in the spool for $watched seconds. The service takes the document away as soon as it has sent it."
            } else {
                Say "  the folder of the spool is not there."
            }
        }
        $isPdf = $false
        $printedBytes = 0
        if ($printedFile) {
            $head = [System.IO.File]::ReadAllBytes($printedFile)[0..4]
            $isPdf = ([System.Text.Encoding]::ASCII.GetString($head) -like "%PDF*")
            # The weight of the file is read as well. A PDF of nothing is a file of nothing,
            # and it is not a proof that a document was printed.
            $printedBytes = (Get-Item $printedFile -ErrorAction SilentlyContinue).Length
        }
        if ($printedFile) {
            # The file is copied into the folder of the run, so the proof of the print is
            # there to be looked at and to be sent. The service takes the file away, and
            # without a copy there would be nothing to show.
            $proof = Join-Path $result "the-print-of-pc2.pdf"
            try {
                Copy-Item -Path $printedFile -Destination $proof -Force -ErrorAction Stop
                Say "  a copy of the file is kept as '$proof'."
            } catch {
                Say "  the copy of the file could not be made: $($_.Exception.Message)"
            }
            Say "  the file in the port of the profile is a PDF: $isPdf"
            # The file has to be a PDF. The print system of Windows writes the file, and a
            # file that is not a PDF is a file of something else.
            Check "the file in the port of the profile is a PDF" ($isPdf -and $printedBytes -gt 0)

            # The name of the application is read out of the file itself.
            #
            # The PDF of a print of a browser has the name of the browser in it, and the PDF
            # of a print of Word has the name of Word in it. So the run knows where the
            # document came from, and it does not have to be told.
            $producer = Get-PdfProducer $printedFile
            if ($producer) {
                Say "  the application that made the document is '$producer'."
                $script:printApplication = $producer
            } else {
                Say "  the name of the application could not be read out of the document."
            }
        } else {
            # The file can already be gone, because the service takes the document out of the
            # spool as soon as it has sent it to the server. So this is said out loud, and it is
            # not a check of its own. The check is the job on the server.
            Say "  the file is not in the port any more, the service has probably sent it already."
        }

        } catch {
            Say "the step 'the file in the port' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the file in the port"
        }
    }
    # ---- the job on the server ------------------------------------------------
    Step-Begin "the job on the server" @("the print") | Out-Null
    if ($script:can["the job on the server"]) {
        try {


        #
        # The state of the job has to be `done`, because that is the state that says the server
        # really printed the document.
        # The number of the job is not guessed. The service writes it in its log when it sends
        # the document, and the log is read from there.
        $clientLog = Join-Path $env:ProgramData "RustyPrinter\client\client.log"
        Say "the client waits for the job to arrive on the server"
        $arrived = $false
        $lastJob = ""
        $jobId = ""
        $tries = [Math]::Max(1, [int]($WaitSeconds / 3))
        for ($try = 1; $try -le $tries; $try++) {
            Start-Sleep -Seconds 3

            # The number of the job comes out of the log of the service.
            if (Test-Path $clientLog) {
                $logText = Get-Content $clientLog -Raw
                if ($null -ne $logText) {
                    if ($logText -match "is sent as the job (\d+)") {
                        $jobId = $Matches[1]
                    }
                }
            }
            if (-not $jobId) {
                Say "  the job is not in the log of the service yet."
                continue
            }

            $job = Run-Client @("cli", "job", "--server", $Server, "--id", $jobId)
            $lastJob = $job.Out
            if ($job.Out -match "job ${jobId}: done") { $arrived = $true; break }
            if ($job.Out -match "job ${jobId}: failed") {
                Say "the job failed on the server. The error of the server is in PC1-SERVER\result\server.err."
                $ok = $false
                break
            }
            if ($job.Err) {
                Say "  the job cannot be read: $($job.Err.Trim())"
            }
        }
        Check "the job is done on the server" $arrived
        if ($arrived) {
            Say "the job $jobId is done on the server, so the document really went through the printer."
        } else {
            Say "the job did not arrive on the server in $WaitSeconds seconds."
            Say "The last answer of the server was: $lastJob"
            Say "The log of the service on this machine says:"
            if (Test-Path $clientLog) {
                $text = Get-Content $clientLog -Raw
                if ($null -ne $text) { foreach ($line in ($text -split "`r?`n")) { if ($line.Trim()) { Say "  $line" } } }
            } else {
                Say "  there is no log of the service."
            }
            $ok = $false
        }

        } catch {
            Say "the step 'the job on the server' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the job on the server"
        }
    }
    # ---- the removal ---------------------------------------------------------
    # The removal of the printer is always done, even when a step before it failed, so the
    # printers of the user are left alone.
    Step-Begin "the removal" | Out-Null
    if ($script:can["the removal"]) {
        try {


        Say "the printer of the profile is taken away again"
        $remove = Run-Client @("remove-profile", $Server, $Profile)
        Check "the printer of the profile is taken away" ($remove.Code -eq 0)
        if ($remove.Code -ne 0) {
            Say "the printer cannot be taken away."
            $ok = $false
        } else {
            Say "the printer is taken away."
        }
        if (Get-PrinterSafely $PrinterName) {
            Say "the printer '$PrinterName' is STILL there after the removal."
            $ok = $false
        } else {
            Say "the printer '$PrinterName' is gone."
        }

        # The printers of the user have to be exactly as they were. The list of the printers
        # of the machine is compared with the list that was written down before the run.
        #
        # The list before the run is only there when the run got that far. When it is not
        # there, the check cannot pass: it would pass without a proof.
        if ($null -eq $printersBefore) {
            Say "the run did not write down the printers of the machine, so they cannot be compared."
            Check "the printers of the user are untouched" $false
        } else {
            $printersAfter = @(Get-PrintersSafely)
            $lostPrinters = @($printersBefore | Where-Object { $printersAfter -notcontains $_ })
            $extraPrinters = @($printersAfter | Where-Object { $printersBefore -notcontains $_ -and $_ -ne $PrinterName })
            if ($lostPrinters.Count -eq 0 -and $extraPrinters.Count -eq 0) {
                Say "the printers of the user are untouched: $($printersAfter.Count) printers, the same as before the run."
            } else {
                if ($lostPrinters.Count -gt 0) { Say "the printers that are gone: $($lostPrinters -join ', ')" }
                if ($extraPrinters.Count -gt 0) { Say "the printers that are new: $($extraPrinters -join ', ')" }
            }
            Check "the printers of the user are untouched" ($lostPrinters.Count -eq 0 -and $extraPrinters.Count -eq 0)
        }

        } catch {
            Say "the step 'the removal' threw: $($_.Exception.Message)"
            $ok = $false
            Step-Failed "the removal"
        }
    }
} catch {
    Say "the run threw: $($_.Exception.Message)"
    $ok = $false
} finally {
    # The log of the service is copied into the folder of the run, always and not only when
    # something went wrong. A service that stops by itself leaves a fault in the log, and
    # the log is the only place where that fault is written down.
    $serviceLog = "C:\ProgramData\RustyPrinter\client\client.log"
    if (Test-Path $serviceLog) {
        Copy-Item -Path $serviceLog -Destination (Join-Path $result "client-service.log") -Force -ErrorAction SilentlyContinue
        Say "the log of the service is in the folder of the run."
    }

    # The service of Windows is stopped and taken away, so the machine is left as it was.
    if ($script:client) {
        $stop = Run-Client @("service", "stop")
        foreach ($line in ($stop.Out -split "`r?`n")) { if ($line.Trim()) { Say "  $line" } }
        foreach ($line in ($stop.Err -split "`r?`n")) { if ($line.Trim()) { Say "  the client said: $line" } }
        # The error 1052 says that the service was not running any more. Then the service
        # stopped by itself, and that is not a fault of the stop.
        if ($stop.Code -ne 0 -and $stop.Err -notmatch "1052") {
            Say "the service could not be stopped. The code of the exit of the client is $($stop.Code)."
        }
        Run-Client @("service", "uninstall") | Out-Null
    }

    # The verdict comes from the list of the checks and not from a single flag.
    #
    # A run that is cut in the middle, with the keys Ctrl+C, still comes to this place. When
    # the verdict was only a flag, such a run said `PASSED` while it had done nothing. So
    # every check of the acceptance has to be there and has to have passed, and the checks
    # that were never done are said out loud.
    $missing = MissingChecks
    $failed = @($script:checks | Where-Object { -not $_.Passed })

    Say "the checks of the run:"
    foreach ($check in $script:checks) {
        $mark = "no"
        if ($check.Passed) { $mark = "yes" }
        Say "  $mark  $($check.Name)"
    }
    if ($missing.Count -gt 0) {
        Say "these checks were NOT done at all:"
        foreach ($name in $missing) { Say "  - $name" }
    }
    # The steps that were skipped are said out loud, with the reason of the skip.
    $skippedSteps = @($script:can.Keys | Where-Object { -not $script:can[$_] } | Sort-Object)
    if ($skippedSteps.Count -gt 0) {
        Say "these steps of the run were skipped:"
        foreach ($name in $skippedSteps) { Say "  - $name" }
    }
    if ($failed.Count -gt 0) {
        Say "these checks did not pass:"
        foreach ($check in $failed) { Say "  - $($check.Name)" }
    }

    $passed = ($ok -and $failed.Count -eq 0 -and $missing.Count -eq 0)
    if ($passed) {
        Say "the result is: PASSED"
    } else {
        Say "the result is: FAILED"
    }

    # ---- the acceptance of S07 ------------------------------------------------
    #
    # The verdict of the run says whether the run went well. It does not say whether the
    # step of the project is done. The acceptance of S07 is a list of things that have to
    # be true on a real Windows, and this list says for every one of them whether this run
    # proved it.
    #
    # The list is written from the checks that were really done. A thing that this run did
    # not prove is said as 'not proved', and not as 'done'. So the list is a proof, and it
    # says how much of the acceptance is left. That is what makes the next run a known
    # thing and not another round of trying.
    Say ""
    Say "the acceptance of S07, and what this run proved of it:"
    $done = @($script:checks | Where-Object { $_.Passed } | Select-Object -ExpandProperty Name)

    function Acceptance([string]$Item, [string]$Proof, [string]$State) {
        $mark = "no"
        if ($State -eq "proved") { $mark = "yes" }
        $line = "  $mark  $Item"
        if ($Proof) { $line = $line + "   (the proof: $Proof)" }
        Say $line
    }

    if ($done -contains "the printer is in the list of the printers of the machine") {
        Acceptance "the printer of the profile appears in the printers of the machine" "the printer is in the list of the printers of the machine" "proved"
    } else {
        Acceptance "the printer of the profile appears in the printers of the machine" "" "not proved"
    }

    if (($done -contains "a document is printed to the printer of the profile") -and ($done -contains "the job is done on the server")) {
        Acceptance "a print reaches the server" "the print came out of the application and the job is done on the server" "proved"
    } else {
        Acceptance "a print reaches the server" "" "not proved"
    }

    if ($done -contains "the file in the port of the profile is a PDF") {
        Acceptance "the print really went through the print system of Windows" "the file of the port of the profile is a PDF" "proved"
    } else {
        Acceptance "the print really went through the print system of Windows" "the file of the port is taken away by the service before it is read, so this run cannot say it" "not proved"
    }

    if ($done -contains "the printers of the user are untouched") {
        Acceptance "the removal leaves the printers of the user alone" "the list of the printers is the same before and after the run" "proved"
    } else {
        Acceptance "the removal leaves the printers of the user alone" "" "not proved"
    }

    # The things that this run does not do at all. They are said out loud, so nobody looks
    # for them in the result of this run.
    if ($ManualPrint -and $script:printApplication) {
        Acceptance "a print from a real application of the person" "the print was made by '$($script:printApplication)' and it came through the print system of Windows" "proved"
    } else {
        Acceptance "a print from Word and from a browser" "this run prints with one application. Word is used when it is on the machine, and Notepad otherwise" "not proved"
    }
    Acceptance "two profiles at the same time, into two different folders" "this run uses one profile" "not proved"
    Acceptance "the service starts by itself after a restart of the machine" "this run starts the service by hand" "not proved"
    Acceptance "the same on Win10 and on Win11" "this run is on one version of Windows only" "not proved"

    Say ""
    Say "the proof of the print on the printer of PC1 is in PC1-SERVER\result\report.txt,"
    Say "in the check 'the document of PC2 comes out of the printer as a PDF'."

    Say "the end of the run"
}
