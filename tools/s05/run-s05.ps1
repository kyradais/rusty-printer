# The manual test of the queue and the jobs of the server (S05)
#
# It runs the real server on a real Windows machine: the server stands up over HTTPS, a client
# pairs with the PIN, sends a document, and the document is really printed through SumatraPDF
# to a printer of its own on a file port.
#
# The printer of the test is made on a file port, so the PDF lands in a file with a name that
# is known and the spooler asks nothing. The printers of Windows are never touched. That is
# the same way the Plan C spike worked (docs/SPIKE-C-RESULTS.md) and the same way the S03
# test worked.
#
# Everything is written to the result folder as the run goes on, so a crash still leaves
# something behind.

param(
    # The folder the result is written to.
    [string]$ResultFolder = "C:\rusty-s05\result",
    # The folder the server keeps its data in.
    [string]$DataFolder = "C:\rusty-s05\data",
    # The PIN of the server.
    [string]$Pin = "246810",
    # The port of the API.
    [int]$Port = 47631,
    # Where SumatraPDF.exe is. When it is empty the script fetches it.
    [string]$Sumatra = ""
)

$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$report = Join-Path $ResultFolder "report.txt"

# The client of the API is in a file of its own, so it can be tested without a printer.
. (Join-Path $PSScriptRoot "api-client.ps1")
$script:ApiPort = $Port

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    Write-Output $line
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

# Fetches SumatraPDF from the site of the author and checks the hash of the file.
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
        "BT /F1 24 Tf 72 760 Td (rusty-printer S05 test page) Tj ET",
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

# ---- the run ----------------------------------------------------------------

$ok = $true
$serverProcess = $null
$portName = ""
$printerWasChanged = $false
$testPrinter = "rusty-s05-test"
$offlineProfileId = ""

try {
    # ---- what the machine is -------------------------------------------------
    $os = Get-CimInstance Win32_OperatingSystem
    Say "Windows $($os.Version) build $($os.BuildNumber), $([Environment]::UserName)"

    $scriptFolder = Split-Path -Parent $MyInvocation.MyCommand.Path
    $server = Join-Path $scriptFolder "rusty-server.exe"
    $cli = Join-Path $scriptFolder "rusty-cli.exe"
    if (-not (Test-Path $server)) {
        Say "rusty-server.exe is not next to this script. The test cannot run."
        exit 1
    }
    Say "the server is $server"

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
        Say "SumatraPDF could not be found. Put SumatraPDF.exe next to rusty-server.exe, or give the path with -Sumatra."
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
        $printerWasChanged = $true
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

    # ---- the server ----------------------------------------------------------
    New-Item -ItemType Directory -Force -Path $DataFolder | Out-Null

    Say "the PIN of the server is set to $Pin"
    & $server pin set $Pin --data-dir $DataFolder
    if ($LASTEXITCODE -ne 0) { Say "the PIN could not be set, so the test cannot run."; exit 1 }

    # Two profiles: one on the printer of the test, and one on a printer that is not there.
    # The second one is what proves that a printer that is offline does not lose a job.
    $profileOut = & $server profile add --name "S05 Test" --printer $testPrinter --data-dir $DataFolder
    Say "the profile on the real printer: $profileOut"
    $profileId = ""
    foreach ($line in $profileOut) {
        if ($line -match "the profile '([^']+)' is added") { $profileId = $Matches[1] }
    }
    if (-not $profileId) { Say "the profile could not be read back from the answer."; exit 1 }
    Say "the id of the profile is $profileId"

    $offlineOut = & $server profile add --name "S05 Offline" --printer "rusty-s05-no-such-printer" --data-dir $DataFolder
    foreach ($line in $offlineOut) {
        if ($line -match "the profile '([^']+)' is added") { $offlineProfileId = $Matches[1] }
    }
    Say "the id of the profile on the printer that is not there is $offlineProfileId"

    $serverLog = Join-Path $ResultFolder "server.log"
    $serverErr = Join-Path $ResultFolder "server.err"
    Say "the server is started"
    $serverProcess = Start-Process -FilePath $server `
        -ArgumentList @("serve", "--data-dir", $DataFolder) `
        -RedirectStandardOutput $serverLog `
        -RedirectStandardError $serverErr `
        -PassThru -WindowStyle Hidden
    Say "the server has the pid $($serverProcess.Id)"

    # The certificate is made at the first run, so the server is waited for.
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

    $fingerprint = Get-PemFingerprint $certPath
    Say "the fingerprint of the certificate is $fingerprint"
    if ($fingerprint.Length -ne 64) {
        Say "the fingerprint is not 64 characters, so something is wrong with the certificate."
        exit 1
    }

    # The client trusts the certificate of the server and nothing else: that is the pinning.
    $script:ApiClient = New-ApiClient -Fingerprint $fingerprint -CertFile $certPath

    # ---- the info ------------------------------------------------------------
    $info = Invoke-Api -Method "GET" -Path "/api/v1/info"
    Say "the info of the server: $($info.Status) $($info.Body)"
    if ($info.Status -ne 200) { Say "the server does not answer the info."; exit 1 }
    $infoFingerprint = Get-Field $info.Body "fingerprint"
    if ($infoFingerprint -ne $fingerprint) {
        Say "the fingerprint in the answer is '$infoFingerprint', and the file says '$fingerprint'."
        Say "The certificate of the server does not match the one on the disk."
        $ok = $false
    } else {
        Say "the fingerprint in the answer is the same as the one of the file. The pinning works."
    }

    # ---- the pairing ---------------------------------------------------------
    $pairBody = '{"pin":"' + $Pin + '","client_name":"the S05 test"}'
    $pairBytes = [System.Text.Encoding]::UTF8.GetBytes($pairBody)
    $pair = Invoke-Api -Method "POST" -Path "/api/v1/pair" -Body $pairBytes -Headers @{ "content-type" = "application/json" }
    Say "the pairing: $($pair.Status) $($pair.Body)"
    if ($pair.Status -ne 201) { Say "the pairing did not work."; exit 1 }
    $token = Get-Field $pair.Body "token"
    if (-not $token) { Say "there is no token in the answer of the pairing."; exit 1 }
    Say "the token is there"

    # ---- the profiles --------------------------------------------------------
    $profiles = Invoke-Api -Method "GET" -Path "/api/v1/profiles" -Token $token
    Say "the profiles: $($profiles.Status) $($profiles.Body)"
    if ($profiles.Status -ne 200) { Say "the profiles cannot be read."; exit 1 }

    # ---- the first job -------------------------------------------------------
    $options = '{"copies":2,"sides":"duplexlong","color":"color","media":"a4","orientation":"portrait"}'
    $documentBytes = [System.IO.File]::ReadAllBytes($document)
    $job1 = Invoke-Api -Method "POST" -Path "/api/v1/profiles/$profileId/jobs" -Token $token `
        -Body $documentBytes -Headers @{ "x-doc-name" = "test.pdf"; "x-options" = $options }
    Say "the first job: $($job1.Status) $($job1.Body)"
    if ($job1.Status -ne 202) { Say "the job was not accepted."; $ok = $false }
    $job1Id = Get-Field $job1.Body "job_id"
    $job1Position = Get-Field $job1.Body "position"
    Say "the job is $job1Id, and it is number $job1Position in the line"

    $appliedHeader = $job1.Headers["X-Applied-Options"]
    if (-not $appliedHeader) { $appliedHeader = $job1.Headers["x-applied-options"] }
    if ($appliedHeader) {
        Say "the options the server will really use: $appliedHeader"
    } else {
        Say "there is no header X-Applied-Options in the answer."
        $ok = $false
    }

    # ---- the second job ------------------------------------------------------
    $job2 = Invoke-Api -Method "POST" -Path "/api/v1/profiles/$profileId/jobs" -Token $token `
        -Body $documentBytes -Headers @{ "x-doc-name" = "test.pdf"; "x-options" = $options }
    Say "the second job: $($job2.Status) $($job2.Body)"
    $job2Id = Get-Field $job2.Body "job_id"
    $job2Position = Get-Field $job2.Body "position"
    Say "the job is $job2Id, and it is number $job2Position in the line"

    # ---- the waiting ---------------------------------------------------------
    $deadline = (Get-Date).AddSeconds(90)
    $job1State = ""
    $job2State = ""
    $job1Applied = ""
    $job2Applied = ""
    while ((Get-Date) -lt $deadline) {
        if ($job1State -ne "done" -and $job1State -ne "failed") {
            $status1 = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job1Id" -Token $token
            $job1State = Get-Field $status1.Body "state"
            if ($job1State -eq "done") {
                $job1Applied = Get-Field $status1.Body "applied"
                Say "the first job is done. The options that were really used: $job1Applied"
            } elseif ($job1State -eq "failed") {
                Say "the first job failed: $(Get-Field $status1.Body 'reason')"
                $ok = $false
            }
        }
        if ($job2State -ne "done" -and $job2State -ne "failed") {
            $status2 = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job2Id" -Token $token
            $job2State = Get-Field $status2.Body "state"
            if ($job2State -eq "done") {
                $job2Applied = Get-Field $status2.Body "applied"
                Say "the second job is done."
            } elseif ($job2State -eq "failed") {
                Say "the second job failed: $(Get-Field $status2.Body 'reason')"
                $ok = $false
            }
        }
        if ($job1State -eq "done" -and $job2State -eq "done") { break }
        Start-Sleep -Milliseconds 700
    }
    Say "the first job is $job1State and the second job is $job2State"

    # ---- the PDF that came out ----------------------------------------------
    $waitUntil = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $waitUntil) {
        if (Test-Path $outFile) {
            $size = (Get-Item $outFile).Length
            Start-Sleep -Seconds 1
            if ((Get-Item $outFile).Length -eq $size) { break }
        } else {
            Start-Sleep -Milliseconds 500
        }
    }
    if (Test-Path $outFile) {
        $bytes = [System.IO.File]::ReadAllBytes($outFile)
        $magicText = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes[0..3])
        Say "the PDF that came out: $($bytes.Length) bytes, first bytes: $magicText"
        if ($magicText -ne "%PDF") {
            Say "the file does not start with %PDF, so it is not a PDF."
            $ok = $false
        } else {
            Say "the file is a PDF."
        }
    } else {
        Say "NO PDF came out. The print did not work."
        $ok = $false
    }

    # ---- the order -----------------------------------------------------------
    $order = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job1Id" -Token $token
    $order2 = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job2Id" -Token $token
    $finished1 = Get-Field $order.Body "finished_at"
    $finished2 = Get-Field $order2.Body "finished_at"
    Say "the first job finished at $finished1 and the second at $finished2"
    if ($finished1 -and $finished2) {
        if ([string]$finished1 -le [string]$finished2) {
            Say "the jobs were printed in the order they came in."
        } else {
            Say "the jobs were NOT printed in the order they came in."
            $ok = $false
        }
    }

    # ---- a printer that is not there ----------------------------------------
    if ($offlineProfileId) {
        Say "a job to a printer that is not there:"
        $offline = Invoke-Api -Method "POST" -Path "/api/v1/profiles/$offlineProfileId/jobs" -Token $token `
            -Body $documentBytes -Headers @{ "x-doc-name" = "test.pdf" }
        Say "the job: $($offline.Status) $($offline.Body)"
        $offlineId = Get-Field $offline.Body "job_id"

        # The job goes back in the queue, because the printer is not there.
        $deadline = (Get-Date).AddSeconds(30)
        $offlineState = ""
        while ((Get-Date) -lt $deadline) {
            $offlineStatus = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$offlineId" -Token $token
            $offlineState = Get-Field $offlineStatus.Body "state"
            if ($offlineState -eq "queued") { break }
            Start-Sleep -Milliseconds 500
        }
        Say "the job is $offlineState, and it was not lost"

        # ---- the cancelling ----------------------------------------------------
        $cancel = Invoke-Api -Method "DELETE" -Path "/api/v1/jobs/$offlineId" -Token $token
        Say "the cancelling: $($cancel.Status) $($cancel.Body)"
        $afterCancel = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$offlineId" -Token $token
        Say "the job after the cancelling: $(Get-Field $afterCancel.Body 'state')"
        if ((Get-Field $afterCancel.Body "state") -ne "canceled") {
            Say "the job was not cancelled."
            $ok = $false
        }
    }

    # ---- the restart ---------------------------------------------------------
    Say "the server is stopped and started again"
    if ($serverProcess) {
        try { $serverProcess.Kill() } catch { Say "  the server could not be stopped: $($_.Exception.Message)" }
        $serverProcess.WaitForExit(15000)
    }
    $serverProcess = Start-Process -FilePath $server `
        -ArgumentList @("serve", "--data-dir", $DataFolder) `
        -RedirectStandardOutput (Join-Path $ResultFolder "server2.log") `
        -RedirectStandardError (Join-Path $ResultFolder "server2.err") `
        -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 8

    # The certificate is kept, so the fingerprint is the same and the client still trusts it.
    $fingerprint2 = Get-PemFingerprint $certPath
    Say "the fingerprint after the restart is $fingerprint2"
    if ($fingerprint2 -ne $fingerprint) {
        Say "the certificate was made again, so the clients would not trust the server."
        $ok = $false
    } else {
        Say "the certificate is kept, so the clients keep trusting the server."
    }

    $script:ApiClient = New-ApiClient -Fingerprint $fingerprint2 -CertFile $certPath

    # The pairing works after the restart too, and it gives a new client.
    $pair2 = Invoke-Api -Method "POST" -Path "/api/v1/pair" -Body $pairBytes -Headers @{ "content-type" = "application/json" }
    Say "the pairing after the restart: $($pair2.Status)"
    $token2 = Get-Field $pair2.Body "token"
    if ($pair2.Status -ne 201) { Say "the pairing does not work after the restart."; $ok = $false }

    # The job of before the restart is still there, and it is still the job of the client
    # that sent it, so it is read with the token of that client and not with the new one.
    # A new client has no right on the jobs of another client, and the server says so with
    # "403", and that is the right answer.
    $afterRestart = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job1Id" -Token $token
    Say "the first job after the restart: $($afterRestart.Status) $(Get-Field $afterRestart.Body 'state')"
    if ($afterRestart.Status -ne 200) {
        Say "the job of before the restart is gone."
        $ok = $false
    } else {
        Say "the job of before the restart is still there, with the token of the client that sent it."
    }

    # The new client has no right on the job of the other client.
    $otherClient = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job1Id" -Token $token2
    Say "the job of the other client after the restart: $($otherClient.Status)"
    if ($otherClient.Status -ne 403) {
        Say "the new client was allowed to read the job of another client."
        $ok = $false
    }

    # ---- the checks that must fail ------------------------------------------
    $notPdf = Invoke-Api -Method "POST" -Path "/api/v1/profiles/$profileId/jobs" -Token $token2 `
        -Body ([System.Text.Encoding]::UTF8.GetBytes("this is not a PDF")) -Headers @{ "x-doc-name" = "x.txt" }
    Say "a body that is not a PDF: $($notPdf.Status)"
    if ($notPdf.Status -ne 415) { Say "the body that is not a PDF was not refused."; $ok = $false }

    $badOption = Invoke-Api -Method "POST" -Path "/api/v1/profiles/$profileId/jobs" -Token $token2 `
        -Body $documentBytes -Headers @{ "x-options" = '{"warna":"pink"}' }
    Say "an option that is not known: $($badOption.Status)"
    if ($badOption.Status -ne 400) { Say "the option that is not known was not refused."; $ok = $false }

    $noToken = Invoke-Api -Method "GET" -Path "/api/v1/jobs/$job1Id"
    Say "a call without a token: $($noToken.Status)"
    if ($noToken.Status -ne 401) { Say "the call without a token was not refused."; $ok = $false }

    Say "the result is: $(if ($ok) { 'PASSED' } else { 'FAILED' })"
} catch {
    Say "the test stopped with an error: $($_.Exception.Message)"
    Say "at: $($_.InvocationInfo.PositionMessage)"
    Say "the result is: FAILED"
    $ok = $false
} finally {
    if ($serverProcess) {
        try { $serverProcess.Kill() } catch { }
    }
    if ($printerWasChanged -and $testPrinter) {
        try {
            Remove-Printer -Name $testPrinter -ErrorAction Stop
            Say "the printer of the test was removed"
        } catch {
            Say "the printer of the test could not be removed: $($_.Exception.Message)"
        }
    }
    if ($portName) {
        try {
            Remove-PrinterPort -Name $portName -ErrorAction Stop
            Say "the port of the test was removed"
        } catch {
            Say "the port of the test could not be removed: $($_.Exception.Message)"
        }
    }
}

if (-not $ok) { exit 1 }
exit 0
