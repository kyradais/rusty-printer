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
#
# The private addresses are the ones of the network of the office. A public address is the
# address of a tunnel or of a router, and the other machine cannot always reach it on the
# port of the discovery. So the private one is asked for first, and the person says yes when
# the public one is the right one.
function Get-LocalAddress() {
    $private = @()
    $public = @()
    try {
        $nets = Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway -ne $null }
        foreach ($net in $nets) {
            foreach ($address in $net.IPv4Address) {
                $ip = $address.IPAddress
                if ($ip -like "127.*") { continue }
                if ($ip -like "10.*" -or $ip -like "192.168.*" -or $ip -like "172.16.*" -or
                    $ip -like "172.17.*" -or $ip -like "172.18.*" -or $ip -like "172.19.*" -or
                    $ip -like "172.2?.*" -or $ip -like "172.3?.*") {
                    $private += $ip
                } else {
                    $public += $ip
                }
            }
        }
    } catch { }
    if ($private.Count -gt 0) { return $private[0] }
    if ($public.Count -gt 0) { return $public[0] }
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

# Get SumatraPDF, the backend of the print.
#
# The portable version is a zip of one file, so it does not touch the machine. The hash of
# the file of that version is checked, so a file that is not the one that is expected is not
# used.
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
    # The answer is written to a file and read back, because the answer of the CLI is a
    # JSON of many lines, and one line of it at a time in the report is only noise.
    $printersFile = Join-Path $ResultFolder "printers.json"
    $printersErr = Join-Path $ResultFolder "printers.err"
    $process = Start-Process -FilePath $cli -ArgumentList @("printers", "--json") `
        -RedirectStandardOutput $printersFile -RedirectStandardError $printersErr `
        -PassThru -WindowStyle Hidden -Wait
    if ($process.ExitCode -ne 0) {
        Say "the printers of the machine cannot be read:"
        $text = Get-Content $printersErr -Raw
        if ($null -ne $text) { Say ("  " + $text.Trim()) }
    } else {
        # Only the names and the ports of the printers are said. The whole answer has the
        # paper sizes of every printer in it, and that is a wall of noise in a report.
        $text = Get-Content $printersFile -Raw
        if ($null -ne $text) {
            $names = @()
            foreach ($line in ($text -split "`r?`n")) {
                if ($line -match '"name"\s*:\s*"([^"]+)"') { $names += $Matches[1] }
                elseif ($line -match '"port"\s*:\s*"([^"]*)"') { $names += "   -> port $($Matches[1])" }
            }
            Say "the printers of the machine:"
            foreach ($name in $names) { Say "   $name" }
        }
    }

    $driverName = "Microsoft Print To PDF"
    if (-not (Get-PrinterDriver -Name $driverName -ErrorAction SilentlyContinue)) {
        Say "the driver '$driverName' is not installed."
        Say "The run needs a printer, and a printer of the machine can be used too."
        Say "Give the name of the printer with -PrinterName and the driver with the machine."
        exit 1
    }

    # ---- the firewall --------------------------------------------------------
    # The port of the API and the port of the discovery have to come in, or nothing can
    # reach this machine from the other one. The rules are made when they are not there
    # already, and they are only made when the script runs as administrator.
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    $isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if ($isAdmin) {
        foreach ($rule in @(
            @{ Name = "rusty-printer server"; Protocol = "TCP"; Port = $Port },
            @{ Name = "rusty-printer discovery"; Protocol = "UDP"; Port = $DiscoveryPort }
        )) {
            $name = "$($rule.Name) $($rule.Port)"
            $exists = Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue
            if ($exists) {
                Say "the firewall rule '$name' is already there"
            } else {
                New-NetFirewallRule -DisplayName $name -Direction Inbound `
                    -Action Allow -Protocol $rule.Protocol -LocalPort $rule.Port `
                    -Profile Any -ErrorAction SilentlyContinue | Out-Null
                Say "the firewall rule '$name' is made"
            }
        }
    } else {
        Say "the script is not run as administrator, so the firewall is not touched."
        Say "The port $Port (TCP) and the port $DiscoveryPort (UDP) have to be open by hand."
    }

    # ---- the PIN and the address --------------------------------------------
    if (-not $Pin) {
        # The PIN is asked for without showing it, and it is never written down.
        $secure = Read-Host "the PIN of the server (six digits)" -AsSecureString
        $Pin = [System.Net.NetworkCredential]::new("", $secure).Password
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
    # The file that is next to this script is used when it is there, and it is downloaded
    # when it is not.
    $sumatra = Join-Path $here "SumatraPDF.exe"
    if (Test-Path $sumatra) {
        Say "SumatraPDF is at $sumatra"
    } else {
        Say "SumatraPDF.exe is not next to this script, so it is downloaded."
        $sumatra = Get-SumatraPDF
    }
    if ($sumatra) {
        $env:RUSTY_SUMATRA = $sumatra
    } else {
        Say "SumatraPDF is not there. The print will not work."
        Say "Put the portable SumatraPDF next to this script and run the script again."
        exit 1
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
    & $server pin set $Pin --data-dir $DataFolder | Out-Null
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
    # The PIN is not in this file. The PIN is the trust of the pairing, so it is given by a
    # person on both machines, and it is never written down.
    $text = @(
        "# The information that PC2 needs. The PIN is not here: a person gives it on both",
        "# machines, and it is never written down.",
        "",
        "address=$Address",
        "profile=$profileId",
        "fingerprint=$fingerprint",
        "printer=$PrinterName"
    ) -join "`n"
    Set-Content -Path $info -Value $text
    Say "the information for PC2 is at $info"

    Say ""
    Say "the server is running. Leave this window open."
    Say "Now run pc2.cmd on PC2."
    Say "PC2 finds the address of PC1 and the profile by itself, and it asks for the PIN."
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
