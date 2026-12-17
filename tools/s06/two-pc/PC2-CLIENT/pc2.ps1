# The run of PC2: the client.
#
# It finds the server of PC1 on the network, pairs with it, sends a document, and waits for
# the job to be done.
#
# The result is in the folder `result` next to this script:
#
#   report.txt        the whole run, written as it goes
#   client-*.out      what the client said, for each call
#   client.toml       the configuration of the client, with the fingerprint and the token
#
# The last line of the report is `the result is: PASSED` or `the result is: FAILED`.

param(
    # The address of PC1 on the network. It is asked for when it is not given here.
    [string]$Address = "",
    # The PIN of the server of PC1. It is asked for when it is not given here.
    [string]$Pin = "",
    # The id of the profile on PC1. It is asked for when it is not given here.
    [string]$Profile = "",
    # The broadcast address of the network of PC2. The global broadcast address is tried as
    # well, and it is refused by a lot of the routers.
    [string]$Broadcast = "",
    # The name the client calls the server by.
    [string]$Server = "kasir",
    # The file of the configuration of the client.
    [string]$ClientConfig = "",
    # The port of the API of the server.
    [int]$Port = 47631,
    # The port of the discovery, on UDP.
    [int]$DiscoveryPort = 47632,
    # The document that is sent. It is made when it is not there.
    [string]$Document = ""
)

$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$result = Join-Path $here "result"
New-Item -ItemType Directory -Force -Path $result | Out-Null
$report = Join-Path $result "report.txt"

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    Write-Host $line
    Add-Content -Path $report -Value $line
}

# Runs the client and says what it said.
#
# Start-Process and not the call with 2>: PowerShell 5.1 wraps what a program writes on its
# error stream into an error record, and that noise lands in the report as if the script
# itself had failed.
$script:callNumber = 0
function Run-Client([string[]]$Arguments) {
    $script:callNumber++
    $name = $Arguments[0]
    $outFile = Join-Path $result ("client-{0:d2}-{1}.out" -f $script:callNumber, $name)
    $errFile = Join-Path $result ("client-{0:d2}-{1}.err" -f $script:callNumber, $name)

    # The configuration of the client is added when the caller did not give one, because two
    # of them would leave the client with the wrong one.
    $all = @($Arguments)
    if ($ClientConfig -and ($all -notcontains "--config")) {
        $all = $all + @("--config", $ClientConfig)
    }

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

    Say ("  the client '{0}' answered {1}" -f ($all -join " "), $code)
    foreach ($line in ($output -split "`r?`n")) { if ($line.Trim()) { Say "    out: $line" } }
    foreach ($line in ($errText -split "`r?`n")) { if ($line.Trim()) { Say "    err: $line" } }
    return @{ Code = $code; Out = $output; Err = $errText }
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
        "BT /F1 24 Tf 72 760 Td (rusty-printer PC2 test page) Tj ET",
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

    [System.IO.File]::WriteAllBytes(
        $Path, [System.Text.Encoding]::GetEncoding(28591).GetBytes($body))
}

# ---- the run ----------------------------------------------------------------

$ok = $true

try {
    $os = Get-CimInstance Win32_OperatingSystem
    Say "Windows $($os.Version) build $($os.BuildNumber), $([Environment]::UserName)"

    $client = Join-Path $here "rusty-client.exe"
    if (-not (Test-Path $client)) {
        Say "rusty-client.exe is not next to this script. The run cannot start."
        exit 1
    }
    $script:client = $client
    Say "the client is $client"

    if (-not $ClientConfig) {
        $ClientConfig = Join-Path $env:ProgramData "rusty-printer\client.toml"
    }
    Say "the file of the configuration of the client is $ClientConfig"
    if (Test-Path $ClientConfig) {
        Say "the file is already there, it is moved out of the way"
        Move-Item -Path $ClientConfig -Destination "$ClientConfig.old" -Force
    }

    # ---- what is needed ------------------------------------------------------
    if (-not $Address) { $Address = Read-Host "the address of PC1 (the IPv4 of ipconfig on PC1)" }
    if (-not $Pin) { $Pin = Read-Host "the PIN of the server of PC1" }
    if (-not $Profile) { $Profile = Read-Host "the id of the profile on PC1 (it is in pc1-info.txt)" }
    if (-not $Document) { $Document = Join-Path $here "test.pdf" }
    Say "the address of PC1 is $Address"
    Say "the PIN is $Pin"
    Say "the profile is $Profile"

    if (-not (Test-Path $Document)) {
        Say "the document is made: $Document"
        New-TestPdf $Document
    }
    Say "the document to send is $Document ($((Get-Item $Document).Length) bytes)"

    # ---- the discovery -------------------------------------------------------
    Say "the client looks for the servers on the network"
    $discoverArgs = @("cli", "discover", "--port", "$DiscoveryPort")
    if ($Broadcast) { $discoverArgs = $discoverArgs + @("--broadcast", $Broadcast) }
    $found = Run-Client $discoverArgs
    if ($found.Code -ne 0) {
        Say "the discovery of the client failed."
        $ok = $false
    } elseif ($found.Out -notmatch [regex]::Escape($Address)) {
        Say "the discovery did not find the server of PC1."
        Say "The address that the client found is in the output above."
        Say "When the router isolates the two machines, the discovery cannot work."
        Say "The pairing by hand still works: the address of PC1 is $Address."
        $ok = $false
    } else {
        Say "the client found the server of PC1 with the discovery."
    }

    # ---- the pairing ---------------------------------------------------------
    Say "the client pairs with the server of PC1"
    $pair = Run-Client @("cli", "pair", "--server", $Server, "--address", "$Address`:$Port", "--pin", $Pin, "--client-name", "PC2")
    if ($pair.Code -ne 0) {
        Say "the pairing of the client failed."
        $ok = $false
    } elseif (-not (Test-Path $ClientConfig)) {
        Say "the pairing did not write the file of the configuration."
        $ok = $false
    } else {
        Say "the file of the configuration is there: $ClientConfig"
        $configText = Get-Content $ClientConfig -Raw
        Add-Content -Path $report -Value $configText
        if ($configText -notmatch "fingerprint") {
            Say "the file of the configuration has no fingerprint in it."
            $ok = $false
        } else {
            Say "the fingerprint of the certificate of PC1 is written down in the configuration."
        }
        if ($configText -notmatch "token") {
            Say "the file of the configuration has no token in it."
            $ok = $false
        } else {
            Say "the token of the client is written down in the configuration."
        }
    }

    # ---- the profiles --------------------------------------------------------
    Say "the client reads the profiles of the server of PC1"
    $profiles = Run-Client @("cli", "profiles", "--server", $Server)
    if ($profiles.Code -ne 0) {
        Say "the client could not read the profiles."
        $ok = $false
    } elseif ($profiles.Out -notmatch [regex]::Escape($Profile)) {
        Say "the profiles do not hold the profile $Profile."
        $ok = $false
    } else {
        Say "the client sees the profile $Profile."
    }

    # ---- the document that is not a PDF --------------------------------------
    $notPdf = Join-Path $here "not-a-pdf.txt"
    Set-Content -Path $notPdf -Value "this is not a PDF"
    Say "the client is given a document that is not a PDF"
    $notPdfAnswer = Run-Client @("cli", "send", "--server", $Server, "--profile", $Profile, $notPdf)
    if ($notPdfAnswer.Code -eq 0) {
        Say "the client sent a document that is not a PDF. That must not happen."
        $ok = $false
    } else {
        Say "the client refused the document that is not a PDF, and it refused it before it went out."
    }

    # ---- the wrong PIN -------------------------------------------------------
    Say "the client pairs with a wrong PIN"
    $wrongPin = Run-Client @("cli", "pair", "--server", "wrong", "--address", "$Address`:$Port", "--pin", "000000")
    if ($wrongPin.Code -eq 0) {
        Say "the client paired with a wrong PIN. That must not happen."
        $ok = $false
    } else {
        Say "the client refused the wrong PIN."
    }

    # ---- the sending ---------------------------------------------------------
    Say "the client sends the document to the printer of PC1"
    $send = Run-Client @("cli", "send", "--server", $Server, "--profile", $Profile, "--copies", "2", $Document)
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
            Say "the job is $jobId, and it is printed on PC1"
        }
    }

    # ---- the state of the job ------------------------------------------------
    if ($jobId) {
        Say "the client waits for the job to be done"
        $state = ""
        for ($try = 1; $try -le 60; $try++) {
            $job = Run-Client @("cli", "job", "--server", $Server, "--id", $jobId)
            if ($job.Out -match "done") { $state = "done"; break }
            if ($job.Out -match "failed") { $state = "failed"; break }
            Start-Sleep -Seconds 2
        }
        if ($state -eq "done") {
            Say "the job is done, so the document came out of the printer of PC1."
        } elseif ($state -eq "failed") {
            Say "the job failed. The error of the server is in PC1-SERVER\result\server.err."
            $ok = $false
        } else {
            Say "the job is not done after a minute and a half."
            $ok = $false
        }
    }

    # ---- the certificate that is not the one that is pinned ------------------
    Say "the fingerprint in the configuration is changed, and the client has to refuse the server"
    $tampered = "$ClientConfig.tampered"
    $configText = Get-Content $ClientConfig -Raw
    $tamperedText = $configText -replace 'fingerprint = "[0-9a-f]+"', 'fingerprint = "0000000000000000000000000000000000000000000000000000000000000000"'
    Set-Content -Path $tampered -Value $tamperedText
    $refused = Run-Client @("cli", "profiles", "--server", $Server, "--config", $tampered)
    if ($refused.Code -eq 0) {
        Say "the client talked to a server whose certificate is not the one that is pinned. That must not happen."
        $ok = $false
    } else {
        Say "the client refused the server whose certificate is not the one that is pinned."
    }

    # ---- the errors ----------------------------------------------------------
    Say "the errors of the client:"
    foreach ($file in @(Get-ChildItem -Path $result -Filter "client-*.err" -ErrorAction SilentlyContinue)) {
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
    if ($ok) {
        Say "the result is: PASSED"
    } else {
        Say "the result is: FAILED"
    }
    Say "the end of the run"
}
