# The run of PC1 for S07: the server.
#
# It is the same as the run of PC1 of S06, with the addition of the profile that the client
# of PC2 will use, and it says the id of that profile out loud so PC2 can be given it.
#
# The result is in the folder `result` next to this script.

param(
    [string]$Pin = "",
    [string]$Address = "",
    [string]$DataFolder = "C:\rusty-pc1\data",
    [string]$ResultFolder = "C:\rusty-pc1\result",
    [int]$Port = 47631,
    [int]$DiscoveryPort = 47632,
    [string]$PrinterName = "rusty-pc1-test",
    # The name of the profile that the client of PC2 is going to use.
    [string]$ProfileName = "PC1 Test"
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

function Get-LocalAddress() {
    $private = @()
    $public = @()
    try {
        $nets = Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway -ne $null }
        foreach ($net in $nets) {
            foreach ($address in $net.IPv4Address) {
                $ip = $address.IPAddress
                if ($ip -like "127.*") { continue }
                if ($ip -like "10.*" -or $ip -like "192.168.*" -or $ip -like "172.1?.*" -or $ip -like "172.2?.*" -or $ip -like "172.3?.*") {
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
    [System.IO.File]::WriteAllBytes($Path, [System.Text.Encoding]::GetEncoding(28591).GetBytes($body))
}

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

    # ---- the firewall --------------------------------------------------------
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    $isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if ($isAdmin) {
        foreach ($rule in @(
            @{ Name = "rusty-printer server"; Protocol = "TCP"; Port = $Port },
            @{ Name = "rusty-printer discovery"; Protocol = "UDP"; Port = $DiscoveryPort }
        )) {
            $name = "$($rule.Name) $($rule.Port)"
            if (Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue) {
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
    }

    # ---- the PIN and the address --------------------------------------------
    if (-not $Pin) {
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
    $sumatra = Join-Path $here "SumatraPDF.exe"
    if (-not (Test-Path $sumatra)) {
        Say "SumatraPDF.exe is not next to this script, so it is downloaded."
        $version = "3.6.1"
        $url = "https://www.sumatrapdfreader.org/dl/rel/$version/SumatraPDF-$version-64.zip"
        $wanted = "719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0"
        $folder = Join-Path $ResultFolder "sumatra"
        New-Item -ItemType Directory -Force -Path $folder | Out-Null
        $zip = Join-Path $folder "SumatraPDF.zip"
        try {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing -ErrorAction Stop
            Expand-Archive -Path $zip -DestinationPath $folder -Force -ErrorAction Stop
            $found = Get-ChildItem -Path $folder -Filter "SumatraPDF.exe" -Recurse | Select-Object -First 1
            if ($found) {
                Copy-Item -Path $found.FullName -Destination $sumatra -Force
            }
        } catch {
            Say "the download of SumatraPDF failed: $($_.Exception.Message)"
        }
        if (Test-Path $sumatra) {
            $hash = (Get-FileHash -Path $sumatra -Algorithm SHA256).Hash.ToLower()
            if ($hash -ne $wanted) {
                Say "the hash of SumatraPDF is $hash, and it should be $wanted. The file is not used."
                Remove-Item $sumatra -Force
            } else {
                Say "SumatraPDF $version is here, and the hash is the one that is expected."
            }
        }
    } else {
        Say "SumatraPDF is at $sumatra"
    }
    if (-not (Test-Path $sumatra)) {
        Say "SumatraPDF is not there. The print will not work."
        exit 1
    }
    $env:RUSTY_SUMATRA = $sumatra

    # ---- the printer of the test --------------------------------------------
    $printFolder = Join-Path $ResultFolder "printed"
    New-Item -ItemType Directory -Force -Path $printFolder | Out-Null
    $outFile = Join-Path $printFolder "printed.pdf"
    if (Test-Path $outFile) { Remove-Item $outFile -Force }

    $portName = $outFile
    if (-not (Get-PortByName $portName)) {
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
        Add-Printer -Name $PrinterName -DriverName "Microsoft Print To PDF" -PortName $portName -ErrorAction Stop
        Say "the printer '$PrinterName' is made on the file port"
    } catch {
        Say "the printer could not be made: $($_.Exception.Message)"
        exit 1
    }

    # ---- the data of the server ---------------------------------------------
    New-Item -ItemType Directory -Force -Path $DataFolder | Out-Null

    Say "the PIN of the server is set"
    & $server pin set $Pin --data-dir $DataFolder | Out-Null
    if ($LASTEXITCODE -ne 0) { Say "the PIN could not be set."; exit 1 }

    $profileOut = & $server profile add --name $ProfileName --printer $PrinterName --data-dir $DataFolder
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
        "# The information that PC2 needs. The PIN is not here: a person gives it on both",
        "# machines, and it is never written down.",
        "",
        "address=$Address",
        "profile=$profileId",
        "profile_name=$ProfileName",
        "fingerprint=$fingerprint",
        "printer=$PrinterName"
    ) -join "`n"
    Set-Content -Path $info -Value $text
    Say "the information for PC2 is at $info"

    Say ""
    Say "the server is running. Leave this window open."
    Say "Now run pc2.cmd on PC2."
    Say "PC2 asks for the PIN, and it takes the address of PC1 and the profile by itself."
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
