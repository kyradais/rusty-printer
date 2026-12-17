# The run of PC1: the server.
#
# It sets the PIN, makes a printer of the test on a file port, makes a profile that points at
# it, and starts the server on the port of the API and on the port of the discovery.
#
# The result is in the folder `result` next to this script:
#
#   pc1-info.txt      the address of PC1, the id of the profile and the fingerprint
#   report.txt        the whole run, written as it goes
#   server.log        what the server said
#   printed\          the PDF that comes out of the printer
#
# The last line of the report is `the result is: PASSED` or `the result is: FAILED`.

param(
    # The PIN of the server. It is asked for when it is not given here.
    [string]$Pin = "",
    # The address of this machine on the network. It is asked for when it is not given here.
    [string]$Address = "",
    # The folder of the data of the server.
    [string]$DataFolder = "C:\rusty-pc1\data",
    # The folder of the result.
    [string]$ResultFolder = "C:\rusty-pc1\result",
    # The port of the API.
    [int]$Port = 47631,
    # The port of the discovery, on UDP.
    [int]$DiscoveryPort = 47632,
    # The name of the printer of the test.
    [string]$PrinterName = "rusty-pc1-test"
)

$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$report = Join-Path $ResultFolder "report.txt"
$info = Join-Path $ResultFolder "pc1-info.txt"

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    Write-Host $line
    Add-Content -Path $report -Value $line
}

function Get-PortByName([string]$Name) {
    try {
        foreach ($p in @(Get-PrinterPort -ErrorAction SilentlyContinue)) {
            if ($p.Name -eq $Name) { return $p }
        }
    } catch { }
    return $null
}

# The address of this machine on the network that is not the loopback.
function Get-LocalAddress() {
    try {
        $nets = Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway -ne $null }
        foreach ($net in $nets) {
            foreach ($address in $net.IPv4Address) {
                if ($address.IPAddress -notlike "127.*") { return $address.IPAddress }
            }
        }
    } catch { }
    return ""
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
        "BT /F1 24 Tf 72 760 Td (rusty-printer PC1 test page) Tj ET",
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
$serverProcess = $null
$portName = ""

try {
    $os = Get-CimInstance Win32_OperatingSystem
    Say "Windows $($os.Version) build $($os.BuildNumber), $([Environment]::UserName)"

    $server = Join-Path $here "rusty-server.exe"
    $cli = Join-Path $here "rusty-cli.exe"
    if (-not (Test-Path $server)) {
        Say "rusty-server.exe is not next to this script. The run cannot start."
        exit 1
    }
    Say "the server is $server"

    # ---- what the machine is -------------------------------------------------
    $printersRaw = & $cli printers --json 2> (Join-Path $ResultFolder "printers.err")
    foreach ($line in @($printersRaw)) { Say "  $_" }

    $driverName = "Microsoft Print To PDF"
    if (-not (Get-PrinterDriver -Name $driverName -ErrorAction SilentlyContinue)) {
        Say "the driver '$driverName' is not installed."
        Say "The run needs a printer, and a printer of the machine can be used too."
        Say "Give the name of the printer with -PrinterName and the driver with the machine."
        exit 1
    }

    # ---- the PIN and the address --------------------------------------------
    if (-not $Pin) {
        $Pin = Read-Host "the PIN of the server (six digits)"
    }
    if ($Pin.Length -ne 6 -or $Pin -notmatch "^[0-9]{6}$") {
        Say "the PIN is not six digits. The run cannot start."
        exit 1
    }

    if (-not $Address) {
        $Address = Get-LocalAddress
        if ($Address) {
            Say "the address of this machine is $Address"
            $answer = Read-Host "is that the address that PC2 can reach? (yes/no)"
            if ($answer -notmatch "^(y|yes)$") {
                $Address = Read-Host "then give the address of PC1"
            }
        } else {
            $Address = Read-Host "the address of PC1 on the network"
        }
    } else {
        Say "the address of PC1 is $Address"
    }

    # ---- SumatraPDF ----------------------------------------------------------
    $sumatra = Join-Path $here "SumatraPDF.exe"
    if (Test-Path $sumatra) {
        Say "SumatraPDF is at $sumatra"
        $env:RUSTY_SUMATRA = $sumatra
    } else {
        Say "SumatraPDF.exe is not next to this script. The print will not work."
        Say "Put the portable SumatraPDF here, or name the printer of the machine with -PrinterName."
    }

    # ---- the printer of the test --------------------------------------------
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
            Say "the port is made"
        } catch {
            Say "the port could not be made: $($_.Exception.Message)"
        }
    }
    Start-Sleep -Milliseconds 700
    if (-not (Get-PortByName $portName)) {
        Say "the port is NOT in the list of the ports, so the printer of the test cannot be made."
        Say "The run needs administrator rights for this."
        exit 1
    }

    if (Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue) {
        Say "a printer named '$PrinterName' is already there, it is removed"
        Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue
    }
    try {
        Add-Printer -Name $PrinterName -DriverName $driverName -PortName $portName -ErrorAction Stop
        Say "the printer '$PrinterName' is made on the file port"
    } catch {
        Say "the printer could not be made: $($_.Exception.Message)"
        exit 1
    }

    # ---- the document --------------------------------------------------------
    $document = Join-Path $ResultFolder "test.pdf"
    New-TestPdf $document
    Say "the document to print is $document ($((Get-Item $document).Length) bytes)"

    # ---- the data of the server ---------------------------------------------
    New-Item -ItemType Directory -Force -Path $DataFolder | Out-Null

    Say "the PIN of the server is set"
    & $server pin set $Pin --data-dir $DataFolder
    if ($LASTEXITCODE -ne 0) { Say "the PIN could not be set."; exit 1 }

    $profileOut = & $server profile add --name "PC1 Test" --printer $PrinterName --data-dir $DataFolder
    foreach ($line in $profileOut) { Say "  $line" }
    $profileId = ""
    foreach ($line in $profileOut) {
        if ($line -match "the profile '([^']+)' is added") { $profileId = $Matches[1] }
    }
    if (-not $profileId) { Say "the profile could not be read back."; exit 1 }
    Say "the id of the profile is $profileId"

    # ---- the server ----------------------------------------------------------
    $serverLog = Join-Path $ResultFolder "server.log"
    $serverErr = Join-Path $ResultFolder "server.err"
    Say "the server is started on the port $Port, and the discovery is on the port $DiscoveryPort"
    $serverProcess = Start-Process -FilePath $server `
        -ArgumentList @("serve", "--data-dir", $DataFolder, "--port", "$Port", "--discovery-port", "$DiscoveryPort") `
        -RedirectStandardOutput $serverLog `
        -RedirectStandardError $serverErr `
        -PassThru -WindowStyle Hidden
    Say "the server has the pid $($serverProcess.Id)"

    # The server says the fingerprint of its certificate when it starts, and that is what
    # the client of PC2 has to see.
    $certPath = Join-Path $DataFolder "tls\cert.pem"
    $waitUntil = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $waitUntil) {
        if ((Test-Path $certPath) -and (Test-Path $serverLog)) {
            $log = Get-Content $serverLog -Raw
            if ($log -and $log -match "the certificate: ([0-9a-f]+)") { break }
        }
        Start-Sleep -Milliseconds 500
    }
    if (-not (Test-Path $certPath)) {
        Say "the certificate of the server did not appear. The server did not start."
        if (Test-Path $serverErr) { Say ("the server said: " + (Get-Content $serverErr -Raw)) }
        exit 1
    }

    $fingerprint = ""
    $log = Get-Content $serverLog -Raw
    if ($log -match "the certificate: ([0-9a-f]+)") { $fingerprint = $Matches[1] }
    Say "the fingerprint of the certificate of the server is $fingerprint"

    # ---- the file of the information for PC2 ---------------------------------
    $text = @(
        "# The information that PC2 needs.",
        "",
        "address=$Address",
        "pin=$Pin",
        "profile=$profileId",
        "fingerprint=$fingerprint",
        "printer=$PrinterName"
    ) -join "`n"
    Set-Content -Path $info -Value $text
    Say "the information for PC2 is at $info"

    Say ""
    Say "the server is running. Leave this window open."
    Say "Now run pc2.cmd on PC2."
    Say "The address of PC1 is $Address, the PIN is $Pin and the profile is $profileId."
    Say ""
    Say "The server is stopped with Ctrl+C."

    $null = $serverProcess.WaitForExit()

} catch {
    Say "the run threw: $($_.Exception.Message)"
    $ok = $false
} finally {
    if ($serverProcess) {
        try { Stop-Process -Id $serverProcess.Id -Force -ErrorAction Stop } catch { }
    }
    try {
        if (Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue) {
            Say "the printer '$PrinterName' is removed"
            Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue
        }
    } catch { }
    try {
        if ($portName -and (Get-PortByName $portName)) {
            Say "the port is removed"
            Remove-PrinterPort -Name $portName -ErrorAction SilentlyContinue
        }
    } catch { }
    Say "the end of the run"
}
