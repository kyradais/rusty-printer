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
    [string]$ProfileName = "PC1 Test",
    # The data of the server is deleted when the run is over, so the next run starts from
    # nothing. This switch keeps the data, for when the run has to be looked at afterwards.
    [switch]$KeepData
)

$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$report = Join-Path $ResultFolder "report.txt"
$info = Join-Path $ResultFolder "pc1-info.txt"

# The checks of the run. The verdict at the end comes from this list and not from a single
# flag, because a run that is cut in the middle still has to say that it did not finish.
$script:checks = New-Object System.Collections.ArrayList

function Check([string]$Name, [bool]$Passed, [string]$Note = "") {
    $mark = "no"
    if ($Passed) { $mark = "yes" }
    $line = "the check '$Name' is $mark"
    if ($Note) { $line = $line + ": $Note" }
    Say $line
    $null = $script:checks.Add([pscustomobject]@{ Name = $Name; Passed = $Passed })
}

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    Write-Host $line
    Add-Content -Path $report -Value $line
}

# The key Ctrl+C is caught here, so the run can stop the server and clean up instead of
# being cut in the middle. Without this, the keys leave the script at once and the files of
# the last run stay on the machine.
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
            // next moment and does the cleaning up on its own.
            e.Cancel = true;
            Asked = true;
        };
    }
}
'@
}
[RustyStop]::Hook()

# A call of the program of the server, with a time.
#
# A call that does not come back in this time is stopped, and the run goes on to its end.
# Without this, one call that hangs takes the whole run down and the run says nothing.
function Run-Server([string[]]$Arguments, [int]$Seconds = 120) {
    $outFile = Join-Path $ResultFolder "server-call.out"
    $errFile = Join-Path $ResultFolder "server-call.err"
    $process = $null
    try {
        $process = Start-Process -FilePath $script:serverExe -ArgumentList $Arguments `
            -RedirectStandardOutput $outFile -RedirectStandardError $errFile `
            -PassThru -WindowStyle Hidden
    } catch {
        Say "  the server cannot be run: $($_.Exception.Message)"
        return @{ Code = 125; Out = ""; Err = "the server cannot be run" }
    }
    if (-not $process) {
        Say "  the server did not start."
        return @{ Code = 125; Out = ""; Err = "the server did not start" }
    }
    $gone = $process.WaitForExit($Seconds * 1000)
    if (-not $gone) {
        Say "  the server did not come back in $Seconds seconds, so it is stopped."
        try { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue } catch { }
        try { $process.WaitForExit(5000) | Out-Null } catch { }
        return @{ Code = 124; Out = ""; Err = "the server did not come back in time" }
    }
    $process.WaitForExit()
    $out = ""
    if (Test-Path $outFile) { $out = Get-Content $outFile -Raw }
    if ($null -eq $out) { $out = "" }
    $err = ""
    if (Test-Path $errFile) { $err = Get-Content $errFile -Raw }
    if ($null -eq $err) { $err = "" }
    return @{ Code = $process.ExitCode; Out = $out; Err = $err }
}

# A slow call of the print system of Windows, with a time.
#
# The print system can wait a long time on a machine where the spooler was just started, and
# a call that waits forever is a call that never comes back. So the call goes into a job of
# the PowerShell and the job is given a time.
function Invoke-WithTimeout([scriptblock]$Work, [int]$Seconds = 45) {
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

function Get-PortByName([string]$Name) {
    $answer = Invoke-WithTimeout {
        foreach ($p in @(Get-PrinterPort -ErrorAction SilentlyContinue)) {
            if ($p.Name -eq $Name) { return $p }
        }
        return $null
    }
    if (-not $answer.Done) {
        Say "the call of the print system of Windows did not answer in time."
        return $null
    }
    return $answer.Value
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
        throw "rusty-server.exe is not next to this script"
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
    Check "the PIN is six digits" ($Pin.Length -eq 6 -and $Pin -match "^[0-9]{6}$")
    if ($Pin.Length -ne 6 -or $Pin -notmatch "^[0-9]{6}$") {
        Say "the PIN is not six digits. The run cannot start."
        $ok = $false
        throw "the PIN is not six digits"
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
        throw "SumatraPDF is not there"
    }
    $env:RUSTY_SUMATRA = $sumatra

    # ---- the printer of the test --------------------------------------------
    $printFolder = Join-Path $ResultFolder "printed"
    New-Item -ItemType Directory -Force -Path $printFolder | Out-Null
    $outFile = Join-Path $printFolder "printed.pdf"
    if (Test-Path $outFile) { Remove-Item $outFile -Force }

    $portName = $outFile
    if (-not (Get-PortByName $portName)) {
        $made = Invoke-WithTimeout {
            try {
                Add-PrinterPort -Name $portName -ErrorAction Stop
                return "made"
            } catch {
                return "the port could not be made: $($_.Exception.Message)"
            }
        }
        if (-not $made.Done) {
            Say "the call of the print system of Windows did not answer in time."
        } else {
            Say "the port is made: $made.Value"
        }
    }
    Start-Sleep -Milliseconds 700
    Check "the port of the test is made" ($null -ne (Get-PortByName $portName))
    if (-not (Get-PortByName $portName)) {
        Say "the port is NOT in the list of the ports, so the printer of the test cannot be made."
        Say "The run needs administrator rights for this."
        $ok = $false
        throw "the port of the test is not made"
    }

    $oldPrinter = Invoke-WithTimeout { Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue }
    if ($oldPrinter.Done -and $oldPrinter.Value) {
        Say "a printer named '$PrinterName' is already there, it is removed"
        Invoke-WithTimeout { Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue } | Out-Null
    }
    $printerMade = $false
    $made = Invoke-WithTimeout {
        try {
            Add-Printer -Name $PrinterName -DriverName "Microsoft Print To PDF" -PortName $portName -ErrorAction Stop
            return "made"
        } catch {
            return "the printer could not be made: $($_.Exception.Message)"
        }
    }
    if (-not $made.Done) {
        Say "the call of the print system of Windows did not answer in time, so the printer of the test is not made."
        $ok = $false
    } else {
        Say "the printer '$PrinterName' is made on the file port: $($made.Value)"
        $printerMade = ($made.Value -eq "made")
    }
    Check "the printer of the test is made" $printerMade
    if (-not $printerMade) { throw "the printer of the test could not be made" }

    # ---- the data of the server ---------------------------------------------
    New-Item -ItemType Directory -Force -Path $DataFolder | Out-Null

    Say "the PIN of the server is set"
    # Every call of the program gets a time. A call that does not come back in this time is
    # stopped, and the run goes on to its end.
    $script:serverExe = $server
    $pinAnswer = Run-Server @("pin", "set", $Pin, "--data-dir", $DataFolder)
    Check "the PIN of the server is set" ($pinAnswer.Code -eq 0)
    if ($pinAnswer.Code -ne 0) {
        Say "the PIN could not be set."
        $ok = $false
        throw "the PIN of the server could not be set"
    }

    $profileAnswer = Run-Server @("profile", "add", "--name", $ProfileName, "--printer", $PrinterName, "--data-dir", $DataFolder)
    $profileOut = @($profileAnswer.Out -split "`r?`n")
    foreach ($line in $profileOut) { if ($line.Trim()) { Say "  $line" } }
    $profileId = ""
    foreach ($line in $profileOut) {
        if ($line -match "the profile '([^']+)' is added") { $profileId = $Matches[1] }
    }
    Check "the profile of the test is made" ([bool]$profileId)
    if (-not $profileId) {
        Say "the profile could not be read back."
        $ok = $false
        throw "the profile of the test could not be made"
    }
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
    Check "the server is running" (Test-Path $certPath)
    if (-not (Test-Path $certPath)) {
        Say "the certificate of the server did not appear. The server did not start."
        if (Test-Path $serverErr) { Say ("the server said: " + (Get-Content $serverErr -Raw)) }
        $ok = $false
        throw "the server did not start"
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
    Say "The server is stopped with the key S, or with the keys Ctrl+C."
    Say "The printer of the test and the port of it are taken away then, and the old data"
    Say "of the server is deleted, so the next run starts from nothing."

    # The run waits here for the person. The keys Ctrl+C set the flag of the stop, and the
    # loop sees it in the next moment. The loop is used and not `WaitForExit`, because that
    # call cannot be cut short with the keys.
    while (-not $serverProcess.HasExited) {
        if ([RustyStop]::Asked) {
            Say "the keys Ctrl+C were used, so the server is stopped and the files are cleaned up."
            break
        }
        # The key S stops the server too, and it is the way to stop it that also cleans up.
        # The key is only read when the window of the run can give it.
        try {
            if ([Console]::KeyAvailable) {
                $key = [Console]::ReadKey($true)
                if ($key.Key -eq [ConsoleKey]::S) {
                    Say "the key S was used, so the server is stopped and the files are cleaned up."
                    break
                }
            }
        } catch {
            # The window cannot give the keys, so the key S cannot be used. The keys Ctrl+C
            # still work.
        }
        Start-Sleep -Milliseconds 500
    }

} catch {
    Say "the run threw: $($_.Exception.Message)"
    $ok = $false
} finally {
    if ($serverProcess) {
        try { Stop-Process -Id $serverProcess.Id -Force -ErrorAction Stop } catch { }
    }
    # The cleaning up has a time too, or a print system that hangs keeps the run from its
    # end, and then the verdict is never said.
    $leftPrinter = Invoke-WithTimeout { Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue }
    if ($leftPrinter.Done -and $leftPrinter.Value) {
        Say "the printer '$PrinterName' is removed"
        Invoke-WithTimeout { Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue } | Out-Null
    }
    if ($portName) {
        # The call of the print system is made here and not through Get-PortByName, because a
        # job of the PowerShell cannot start a job of the PowerShell inside it.
        $leftPort = Invoke-WithTimeout {
            foreach ($p in @(Get-PrinterPort -ErrorAction SilentlyContinue)) {
                if ($p.Name -eq $portName) { return $p }
            }
            return $null
        }
        if ($leftPort.Done -and $leftPort.Value) {
            Say "the port is removed"
            Invoke-WithTimeout { Remove-PrinterPort -Name $portName -ErrorAction SilentlyContinue } | Out-Null
        }
    }

    # The old files of the last run go away, so the next run starts from nothing: the data
    # of the server with its certificate and its profiles, the PDF of the test, and the
    # SumatraPDF that was downloaded.
    if (-not $KeepData) {
        foreach ($folder in @($DataFolder, (Join-Path $ResultFolder "printed"), (Join-Path $ResultFolder "sumatra"))) {
            if (-not $folder) { continue }
            if (-not (Test-Path $folder)) { continue }
            $count = @(Get-ChildItem -Path $folder -Recurse -File -ErrorAction SilentlyContinue).Count
            if ($count -eq 0) { continue }
            try {
                Remove-Item -Path $folder -Recurse -Force -ErrorAction Stop
                Say "the old files in '$folder' are deleted ($count files), so the next run starts from nothing."
            } catch {
                Say "the old files in '$folder' could not be deleted: $($_.Exception.Message)"
            }
        }
    } else {
        Say "the data of the server is kept, because the switch -KeepData was given."
    }

    # The verdict comes from the list of the checks and not from a single flag. A run that
    # is cut in the middle says FAILED and says what was not done.
    $failed = @($script:checks | Where-Object { -not $_.Passed })
    Say "the checks of the run:"
    foreach ($check in $script:checks) {
        $mark = "no"
        if ($check.Passed) { $mark = "yes" }
        Say "  $mark  $($check.Name)"
    }
    if ($failed.Count -gt 0) {
        Say "these checks did not pass:"
        foreach ($check in $failed) { Say "  - $($check.Name)" }
    }
    if ($ok -and $failed.Count -eq 0) {
        Say "the result is: PASSED"
    } else {
        Say "the result is: FAILED"
    }
    Say "the end of the run"
}
