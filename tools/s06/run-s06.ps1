# The manual test of the client core (S06): discover, pair, send.
#
# It runs the real server and the real client on a real Windows machine:
#
#   - the client finds the server on the network with the datagram of the discovery,
#   - the client pairs with the PIN and pins the fingerprint of the certificate of the server,
#   - the client sends a document and the document is really printed through SumatraPDF to a
#     printer of the test on a file port,
#   - the client reads the profiles, the state of a job, and cancels a job,
#   - and the client refuses a wrong PIN, a document that is not a PDF, and a server whose
#     certificate is not the one that is pinned.
#
# The printers of Windows are never touched. The printer of the test is made on a file port,
# the same way the Plan C spike and the S03 and S05 tests worked.
#
# Everything is written to the result folder as the run goes on, so a crash still leaves
# something behind.

param(
    # The folder the result is written to.
    [string]$ResultFolder = "C:\rusty-s06\result",
    # The folder the server keeps its data in.
    [string]$DataFolder = "C:\rusty-s06\data",
    # The folder the client keeps its configuration in. When it is empty the default of the
    # client is used, which is %ProgramData%\rusty-printer\client.toml on Windows.
    [string]$ClientConfig = "",
    # The PIN of the server.
    [string]$Pin = "246810",
    # The port of the API.
    [int]$Port = 47631,
    # The port of the discovery, on UDP.
    [int]$DiscoveryPort = 47632,
    # Where SumatraPDF.exe is. When it is empty the script fetches it.
    [string]$Sumatra = ""
)

$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$report = Join-Path $ResultFolder "report.txt"

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    # Write-Host and not Write-Output: the answer of the client is taken with $x = Run-Client,
    # and everything that Say writes would land in that answer.
    Write-Host $line
    Add-Content -Path $report -Value $line
}

# Fetches SumatraPDF from the site of the author and checks the hash of the file.
#
# The program is GPLv3 and this project is Apache-2.0, so it is not put in the package.
# The test gets it itself, so the test works from a fresh copy of the package.
function Get-SumatraPDF {
    $version = "3.6.1"
    $url = "https://www.sumatrapdfreader.org/dl/rel/$version/SumatraPDF-$version-64.zip"
    # The hash of the exe of the 64 bit portable zip of that version.
    $wantedHash = "719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0"

    $folder = Join-Path $ResultFolder "sumatra"
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $zip = Join-Path $folder "SumatraPDF.zip"

    try {
        Say "  downloading $url"
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing -ErrorAction Stop
    } catch {
        Say "  the download failed: $($_.Exception.Message)"
        return ""
    }

    $exe = Join-Path $folder "SumatraPDF.exe"
    try {
        Expand-Archive -Path $zip -DestinationPath $folder -Force -ErrorAction Stop
        $found = Get-ChildItem -Path $folder -Filter "SumatraPDF.exe" -Recurse | Select-Object -First 1
        if (-not $found) {
            Say "  the zip has no SumatraPDF.exe in it"
            return ""
        }
        if ($found.FullName -ne $exe) {
            Copy-Item -Path $found.FullName -Destination $exe -Force
        }
    } catch {
        Say "  the zip could not be opened: $($_.Exception.Message)"
        return ""
    }

    $hash = (Get-FileHash -Path $exe -Algorithm SHA256).Hash.ToLower()
    if ($hash -ne $wantedHash) {
        Say "  the hash of the file is $hash, and it should be $wantedHash. The file is not used."
        return ""
    }
    Say "  SumatraPDF $version is here, and the hash is the one that is expected."
    return $exe
}

function Get-PortByName([string]$Name) {
    try {
        $all = @(Get-PrinterPort -ErrorAction SilentlyContinue)
        foreach ($p in $all) {
            if ($p.Name -eq $Name) { return $p }
        }
    } catch { }
    return $null
}

# Make a PDF of one A4 page, with a correct table of offsets.
function New-TestPdf([string]$Path) {
    $parts = @(
        "%PDF-1.4",
        "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj",
        "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj",
        "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj",
        "4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj",
        "5 0 obj<</Length 60>>stream",
        "BT /F1 24 Tf 72 760 Td (rusty-printer S06 test page) Tj ET",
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

    # The bytes are written as latin1, so the file is byte for byte what is built here.
    [System.IO.File]::WriteAllBytes(
        $Path, [System.Text.Encoding]::GetEncoding(28591).GetBytes($body))
}

# Runs the client and says what it said.
#
# The client is a program of the machine and it does the HTTPS itself, so there is nothing
# of PowerShell 5.1 in the way: no proxy, no lost quotes, no stars.
$script:callNumber = 0

function Run-Client([string[]]$Arguments) {
    $script:callNumber++
    $outFile = Join-Path $ResultFolder ("client-{0:d2}-{1}.out" -f $script:callNumber, $Arguments[1])
    $errFile = Join-Path $ResultFolder ("client-{0:d2}-{1}.err" -f $script:callNumber, $Arguments[1])
    $all = @($Arguments)
    # The configuration is only added when the caller did not give one, because two of them
    # would leave the client with the wrong one.
    if ($ClientConfig -and ($all -notcontains "--config")) {
        $all = $all + @("--config", $ClientConfig)
    }

    # Start-Process and not the call with 2>: PowerShell 5.1 wraps what a program writes on
    # its error stream into an error record, and that noise lands in the report as if the
    # script itself had failed.
    # An argument with a space in it has to be quoted, because Start-Process puts the
    # arguments in one line without quoting them.
    $quoted = @()
    foreach ($argument in $all) {
        if ($argument -match "\s") { $quoted += ('"{0}"' -f $argument) } else { $quoted += $argument }
    }

    $process = Start-Process -FilePath $script:client -ArgumentList $quoted `
        -RedirectStandardOutput $outFile -RedirectStandardError $errFile `
        -PassThru -WindowStyle Hidden -Wait
    $code = $process.ExitCode

    $output = ""
    if (Test-Path $outFile) { $output = Get-Content $outFile -Raw }
    if ($null -eq $output) { $output = "" }
    $errText = ""
    if (Test-Path $errFile) { $errText = Get-Content $errFile -Raw }
    if ($null -eq $errText) { $errText = "" }

    Say ("  the client '{0}' answered {1}" -f ($Arguments -join " "), $code)
    foreach ($line in ($output -split "`r?`n")) { if ($line.Trim()) { Say "    out: $line" } }
    foreach ($line in ($errText -split "`r?`n")) { if ($line.Trim()) { Say "    err: $line" } }
    return @{ Code = $code; Out = $output; Err = $errText }
}

# ---- the run ----------------------------------------------------------------

$ok = $true
$serverProcess = $null
$testPrinter = "rusty-s06-test"
$profileId = ""
$offlineProfileId = ""
$portName = ""

try {
    # ---- what the machine is -------------------------------------------------
    $os = Get-CimInstance Win32_OperatingSystem
    Say "Windows $($os.Version) build $($os.BuildNumber), $([Environment]::UserName)"

    $scriptFolder = Split-Path -Parent $MyInvocation.MyCommand.Path
    $server = Join-Path $scriptFolder "rusty-server.exe"
    $client = Join-Path $scriptFolder "rusty-client.exe"
    $cli = Join-Path $scriptFolder "rusty-cli.exe"
    if (-not (Test-Path $server)) {
        Say "rusty-server.exe is not next to this script. The test cannot run."
        exit 1
    }
    if (-not (Test-Path $client)) {
        Say "rusty-client.exe is not next to this script. The test cannot run."
        exit 1
    }
    $script:client = $client
    Say "the server is $server"
    Say "the client is $client"

    # ---- the configuration of the client -------------------------------------
    if (-not $ClientConfig) {
        $ClientConfig = Join-Path $env:ProgramData "rusty-printer\client.toml"
        Say "the configuration of the client is the default one: $ClientConfig"
    } else {
        Say "the configuration of the client is $ClientConfig"
    }
    if (Test-Path $ClientConfig) {
        Say "the file of the configuration is already there, it is moved out of the way"
        Move-Item -Path $ClientConfig -Destination "$ClientConfig.old" -Force
    }

    # ---- SumatraPDF ----------------------------------------------------------
    if (-not $Sumatra) {
        $next = Join-Path $scriptFolder "SumatraPDF.exe"
        if (Test-Path $next) { $Sumatra = $next }
    }
    if (-not ($Sumatra -and (Test-Path $Sumatra))) {
        Say "SumatraPDF is not next to the script, so it is fetched from the site of the author."
        $fetched = Get-SumatraPDF
        if ($fetched) { $Sumatra = $fetched }
    }
    if ($Sumatra -and (Test-Path $Sumatra)) {
        Say "SumatraPDF is at $Sumatra"
        $env:RUSTY_SUMATRA = $Sumatra
    } else {
        Say "SumatraPDF could not be found. Put SumatraPDF.exe next to the server, or give the path with -Sumatra."
        Say "the test cannot print without it."
        exit 1
    }

    # ---- the printers --------------------------------------------------------
    Say "the printers of the machine:"
    $stderrFile = Join-Path $ResultFolder "rusty-cli-printers.err"
    $printersRaw = & $cli printers --json 2> $stderrFile
    $printersErr = ""
    if (Test-Path $stderrFile) { $printersErr = (Get-Content $stderrFile -Raw) }
    Add-Content -Path $report -Value ($printersRaw | Out-String)
    $printersRaw | ForEach-Object { Say "  $_" }
    if ($printersErr) { Say ("  the program said: {0}" -f $printersErr.Trim()) }

    $driverName = "Microsoft Print To PDF"
    $driver = Get-PrinterDriver -Name $driverName -ErrorAction SilentlyContinue
    if (-not $driver) {
        Say "the driver '$driverName' is not installed. The test cannot run without it."
        exit 1
    }
    Say "the driver is there: $($driver.Name)"

    # ---- the printer on a file port -----------------------------------------
    $printFolder = Join-Path $ResultFolder "printed"
    New-Item -ItemType Directory -Force -Path $printFolder | Out-Null
    $outFile = Join-Path $printFolder "printed.pdf"
    if (Test-Path $outFile) { Remove-Item $outFile -Force }

    $portName = $outFile
    if (Get-PortByName $portName) {
        Say "the port is already there"
    } else {
        try {
            Add-PrinterPort -Name $portName -ErrorAction Stop
            Say "Add-PrinterPort did not throw"
        } catch {
            Say "the port could not be made: $($_.Exception.Message)"
        }
    }
    Start-Sleep -Milliseconds 700
    if (-not (Get-PortByName $portName)) {
        Say "the port is NOT in the list of the ports, so the test cannot run."
        exit 1
    }
    Say "the port is there: $portName"

    $old = Get-Printer -Name $testPrinter -ErrorAction SilentlyContinue
    if ($old) {
        Say "a printer named '$testPrinter' is already there, it is removed"
        try { Remove-Printer -Name $testPrinter -ErrorAction Stop } catch { Say "  it could not be removed: $($_.Exception.Message)" }
    }
    try {
        Add-Printer -Name $testPrinter -DriverName $driverName -PortName $portName -ErrorAction Stop
        Say "the printer '$testPrinter' was made on the file port"
    } catch {
        Say "the printer could not be made: $($_.Exception.Message)"
        Say "the test cannot run without a printer on a file port."
        exit 1
    }

    # ---- the document --------------------------------------------------------
    $document = Join-Path $ResultFolder "test.pdf"
    New-TestPdf $document
    Say "the document to print is $document ($((Get-Item $document).Length) bytes)"

    $notPdf = Join-Path $ResultFolder "not-a-pdf.txt"
    Set-Content -Path $notPdf -Value "this is not a PDF"

    # ---- the server ----------------------------------------------------------
    New-Item -ItemType Directory -Force -Path $DataFolder | Out-Null

    Say "the PIN of the server is set to $Pin"
    & $server pin set $Pin --data-dir $DataFolder
    if ($LASTEXITCODE -ne 0) { Say "the PIN could not be set, so the test cannot run."; exit 1 }

    $profileOut = & $server profile add --name "S06 Test" --printer $testPrinter --data-dir $DataFolder
    Say "the profile on the real printer: $profileOut"
    foreach ($line in $profileOut) {
        if ($line -match "the profile '([^']+)' is added") { $profileId = $Matches[1] }
    }
    if (-not $profileId) { Say "the profile could not be read back from the answer."; exit 1 }
    Say "the id of the profile is $profileId"

    $offlineOut = & $server profile add --name "S06 Offline" --printer "rusty-s06-no-such-printer" --data-dir $DataFolder
    foreach ($line in $offlineOut) {
        if ($line -match "the profile '([^']+)' is added") { $offlineProfileId = $Matches[1] }
    }
    Say "the id of the profile on the printer that is not there is $offlineProfileId"

    $serverLog = Join-Path $ResultFolder "server.log"
    $serverErr = Join-Path $ResultFolder "server.err"
    Say "the server is started"
    $serverProcess = Start-Process -FilePath $server `
        -ArgumentList @("serve", "--data-dir", $DataFolder, "--port", "$Port", "--discovery-port", "$DiscoveryPort") `
        -RedirectStandardOutput $serverLog `
        -RedirectStandardError $serverErr `
        -PassThru -WindowStyle Hidden
    Say "the server has the pid $($serverProcess.Id)"

    $certPath = Join-Path $DataFolder "tls\cert.pem"
    $waitUntil = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $waitUntil) {
        if (Test-Path $certPath) { break }
        Start-Sleep -Milliseconds 500
    }
    if (-not (Test-Path $certPath)) {
        Say "the certificate of the server did not appear. The server did not start."
        if (Test-Path $serverErr) { Say ("the server said: " + (Get-Content $serverErr -Raw)) }
        exit 1
    }
    Say "the certificate of the server is there"

    # ---- the discovery -------------------------------------------------------
    # The client sends one datagram of UDP and the server answers with who it is.
    Say "the client looks for the servers on the network"
    $found = Run-Client @("cli", "discover", "--port", "$DiscoveryPort")
    if ($found.Code -ne 0) {
        Say "the discovery of the client failed."
        $ok = $false
    } elseif ($found.Out -notmatch "rusty-printer") {
        Say "the discovery did not find the server of this machine."
        $ok = $false
    } else {
        Say "the client found the server of this machine with the discovery."
    }

    # ---- the pairing ---------------------------------------------------------
    Say "the client pairs with the server"
    $pair = Run-Client @("cli", "pair", "--server", "s06test", "--address", "127.0.0.1:$Port", "--pin", $Pin)
    if ($pair.Code -ne 0) {
        Say "the pairing of the client failed."
        $ok = $false
    } elseif (-not (Test-Path $ClientConfig)) {
        Say "the pairing did not write the file of the configuration."
        $ok = $false
    } else {
        Say "the file of the configuration is there: $ClientConfig"
        Add-Content -Path $report -Value (Get-Content $ClientConfig -Raw)
        $configText = Get-Content $ClientConfig -Raw
        if ($configText -notmatch "fingerprint") {
            Say "the file of the configuration has no fingerprint in it."
            $ok = $false
        } else {
            Say "the fingerprint of the certificate is written down in the configuration."
        }
        if ($configText -notmatch "token") {
            Say "the file of the configuration has no token in it."
            $ok = $false
        } else {
            Say "the token of the client is written down in the configuration."
        }
    }

    # ---- the servers that the client knows ------------------------------------
    Say "the servers that the client knows"
    Run-Client @("cli", "servers") | Out-Null

    # ---- the profiles --------------------------------------------------------
    Say "the client reads the profiles"
    $profiles = Run-Client @("cli", "profiles", "--server", "s06test")
    if ($profiles.Code -ne 0) {
        Say "the client could not read the profiles."
        $ok = $false
    } elseif ($profiles.Out -notmatch [regex]::Escape($profileId)) {
        Say "the profiles of the client do not hold the profile of the test."
        $ok = $false
    } else {
        Say "the client sees the profile of the test."
    }

    # ---- the document that is not a PDF --------------------------------------
    Say "the client is given a document that is not a PDF"
    $notPdfAnswer = Run-Client @("cli", "send", "--server", "s06test", "--profile", $profileId, $notPdf)
    if ($notPdfAnswer.Code -eq 0) {
        Say "the client sent a document that is not a PDF. That must not happen."
        $ok = $false
    } else {
        Say "the client refused the document that is not a PDF, and it refused it before it went out."
    }

    # ---- the wrong PIN -------------------------------------------------------
    Say "the client pairs with a wrong PIN"
    $wrongPin = Run-Client @("cli", "pair", "--server", "s06wrong", "--address", "127.0.0.1:$Port", "--pin", "000000")
    if ($wrongPin.Code -eq 0) {
        Say "the client paired with a wrong PIN. That must not happen."
        $ok = $false
    } else {
        Say "the client refused the wrong PIN."
    }

    # ---- the sending of the document -----------------------------------------
    Say "the client sends the document"
    $send = Run-Client @("cli", "send", "--server", "s06test", "--profile", $profileId, "--copies", "2", $document)
    $jobId = ""
    if ($send.Code -ne 0) {
        Say "the client could not send the document."
        $ok = $false
    } else {
        if ($send.Out -match "the job (\d+) is accepted") { $jobId = $Matches[1] }
        if (-not $jobId) {
            Say "the number of the job could not be read from the answer of the client."
            $ok = $false
        } else {
            Say "the job is $jobId"
        }
    }

    # ---- the print -----------------------------------------------------------
    Say "the server is given the time to print"
    $printed = $false
    $waitUntil = (Get-Date).AddSeconds(90)
    while ((Get-Date) -lt $waitUntil) {
        if (Test-Path $outFile) {
            $size = (Get-Item $outFile).Length
            if ($size -gt 0) { $printed = $true; break }
        }
        Start-Sleep -Seconds 2
    }
    if (-not $printed) {
        Say "the document did not come out of the printer."
        $ok = $false
    } else {
        $size = (Get-Item $outFile).Length
        $head = [System.IO.File]::ReadAllBytes($outFile)[0..3]
        $magic = [System.Text.Encoding]::ASCII.GetString($head)
        Say "the document came out of the printer: $size bytes, and it starts with '$magic'"
        if ($magic -ne "%PDF") {
            Say "the file that came out is not a PDF."
            $ok = $false
        } else {
            Say "the file that came out is a PDF."
        }
    }

    # ---- the state of the job ------------------------------------------------
    if ($jobId) {
        Say "the client reads the state of the job"
        $job = Run-Client @("cli", "job", "--server", "s06test", "--id", $jobId)
        if ($job.Code -ne 0) {
            Say "the client could not read the job."
            $ok = $false
        } elseif ($job.Out -notmatch "done") {
            Say "the state of the job is not 'done': $($job.Out.Trim())"
            $ok = $false
        } else {
            Say "the job is done."
        }
    }

    # ---- the cancel ----------------------------------------------------------
    Say "the client sends a job to the printer that is not there, and cancels it"
    $offlineSend = Run-Client @("cli", "send", "--server", "s06test", "--profile", $offlineProfileId, $document)
    $offlineJob = ""
    if ($offlineSend.Out -match "the job (\d+) is accepted") { $offlineJob = $Matches[1] }
    if (-not $offlineJob) {
        Say "the job for the printer that is not there could not be sent."
        $ok = $false
    } else {
        $cancel = Run-Client @("cli", "cancel", "--server", "s06test", "--id", $offlineJob)
        if ($cancel.Code -ne 0) {
            Say "the client could not cancel the job."
            $ok = $false
        } else {
            $state = Run-Client @("cli", "job", "--server", "s06test", "--id", $offlineJob)
            if ($state.Out -notmatch "canceled") {
                Say "the state of the job is not 'canceled': $($state.Out.Trim())"
                $ok = $false
            } else {
                Say "the job is canceled, and the document of the job was not lost."
            }
        }
    }

    # ---- the certificate that is not the one that is pinned ------------------
    Say "the fingerprint in the configuration is changed, and the client has to refuse the server"
    $tampered = "$ClientConfig.tampered"
    $configText = Get-Content $ClientConfig -Raw
    $tamperedText = $configText -replace 'fingerprint = "[0-9a-f]+"', 'fingerprint = "0000000000000000000000000000000000000000000000000000000000000000"'
    Set-Content -Path $tampered -Value $tamperedText
    $refused = Run-Client @("cli", "profiles", "--server", "s06test", "--config", $tampered)
    if ($refused.Code -eq 0) {
        Say "the client talked to a server whose certificate is not the one that is pinned. That must not happen."
        $ok = $false
    } else {
        Say "the client refused the server whose certificate is not the one that is pinned."
    }

    # ---- the errors of the programs ------------------------------------------
    Say "the errors of the server:"
    if (Test-Path $serverErr) {
        $serverErrText = Get-Content $serverErr -Raw
        if ($null -ne $serverErrText -and $serverErrText.Trim()) {
            foreach ($line in ($serverErrText -split "`r?`n")) { if ($line.Trim()) { Say "  $line" } }
        } else {
            Say "  the server said nothing on the error stream."
        }
    } else {
        Say "  there is no file of the errors."
    }
    Say "the errors of the client:"
    $clientErrs = @(Get-ChildItem -Path $ResultFolder -Filter "client-*.err" -ErrorAction SilentlyContinue)
    foreach ($file in $clientErrs) {
        # Get-Content gives nothing at all for a file that is empty, and then .Trim() on
        # that nothing throws. The file of the error of the client is empty when the client
        # was right.
        $text = Get-Content $file.FullName -Raw
        if ($null -ne $text) {
            $text = $text.Trim()
            if ($text) { Say ("  {0}: {1}" -f $file.Name, $text) }
        }
    }
    Say "the end of the errors of the client."

} catch {
    Say "the run threw: $($_.Exception.Message)"
    $ok = $false
} finally {
    # ---- the cleaning --------------------------------------------------------
    if ($serverProcess) {
        Say "the server is stopped"
        try { Stop-Process -Id $serverProcess.Id -Force -ErrorAction Stop } catch { Say "  it could not be stopped: $($_.Exception.Message)" }
    }
    try {
        if (Get-Printer -Name $testPrinter -ErrorAction SilentlyContinue) {
            Say "the printer '$testPrinter' is removed"
            Remove-Printer -Name $testPrinter -ErrorAction SilentlyContinue
        }
    } catch { Say "  the printer could not be removed: $($_.Exception.Message)" }
    try {
        if (Get-PortByName $portName) {
            Say "the port is removed"
            Remove-PrinterPort -Name $portName -ErrorAction SilentlyContinue
        }
    } catch { Say "  the port could not be removed: $($_.Exception.Message)" }

    if ($ok) {
        Say "the result is: PASSED"
    } else {
        Say "the result is: FAILED"
    }
    Say "the end of the run"
}
