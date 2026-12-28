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
    # Choose the printer that the documents of PC2 are printed on.
    #
    # The list of the printers of the machine is shown, and the person chooses one of them.
    # The printer that is chosen gets a profile on the server, and the documents that come
    # from PC2 are printed on it.
    #
    # A printer that is chosen is never taken away at the end of the run. It belongs to the
    # person, and the printers of the person are left alone. The printer of the test, with
    # the file port of its own, is only made when the name of it is given.
    [switch]$ChoosePrinter,
    # Do not make the printer of the test. It is used when the printer of the person is
    # chosen, because then the printer of the test would only take up space.
    [switch]$NoTestPrinter,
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

# The run is good until it is not good. It starts as good, and the flag is set to not good
# when something goes wrong. The summary of the checks uses this flag, so the flag has to be
# there before the first check. The name has the `script:` in front of it, so the function
# that writes the summary sees it too.
$script:ok = $true

function Check([string]$Name, [bool]$Passed, [string]$Note = "") {
    $mark = "no"
    if ($Passed) { $mark = "yes" }
    $line = "the check '$Name' is $mark"
    if ($Note) { $line = $line + ": $Note" }
    Say $line
    $null = $script:checks.Add([pscustomobject]@{ Name = $Name; Passed = $Passed })
    Write-CheckSummary
}

# The summary of the checks is written again after every check, and not only at the end of
# the run.
#
# The run waits for a person, and the window can be closed with the key of the mouse. When
# the window is closed, the part of the script that runs at the end is never run, and the
# report of the run has no verdict in it. So the summary is written into a file of its own
# after every check, and that file says how the run is going on at every moment.
function Write-CheckSummary {
    $lines = @()
    $lines += "the checks of the run:"
    foreach ($check in $script:checks) {
        $mark = "no"
        if ($check.Passed) { $mark = "yes" }
        $lines += "  $mark  $($check.Name)"
    }
    $bad = @($script:checks | Where-Object { -not $_.Passed })
    if ($bad.Count -gt 0) {
        $lines += "these checks did not pass:"
        foreach ($check in $bad) { $lines += "  - $($check.Name)" }
    }
    # The flag of the run is read with its full name, because a function does not see the
    # variables of the script around it on its own. Without the full name the flag is
    # always empty here, and every run would say FAILED.
    if ($bad.Count -eq 0 -and $script:checks.Count -gt 0 -and $script:ok) {
        $lines += "the result is: PASSED"
    } else {
        $lines += "the result is: FAILED"
    }
    Set-Content -Path (Join-Path $ResultFolder "checks.txt") -Value $lines -Encoding UTF8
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
# A call of the program of the server, with a time.
#
# The program is started with the .NET and not with Start-Process, because Start-Process
# gives back a process object whose ExitCode is empty when the program was quick. Then the
# code of the exit is nothing, and a call that worked looked like a call that failed.
#
# The output and the error of the program are read while it runs, so a program that fills
# the pipe cannot make the run wait for ever.
function Run-Server([string[]]$Arguments, [int]$Seconds = 120) {
    # The call is made in a job of the PowerShell, and the job is given a time.
    #
    # The call is not made with Start-Process, because the object that Start-Process gives
    # back does not have the code of the exit of a program that was quick. Then the code was
    # nothing, and a call that worked looked like a call that failed.
    $outFile = Join-Path $ResultFolder "server-call.out"
    $errFile = Join-Path $ResultFolder "server-call.err"
    $codeFile = Join-Path $ResultFolder "server-call.code"

    $job = Start-Job -ScriptBlock {
        param($exe, $argList, $outPath, $errPath, $codePath)
        & $exe @argList 1> $outPath 2> $errPath
        $code = $LASTEXITCODE
        if ($null -eq $code) { $code = 0 }
        Set-Content -Path $codePath -Value $code
    } -ArgumentList $script:serverExe, $Arguments, $outFile, $errFile, $codeFile

    if (-not (Wait-Job $job -Timeout $Seconds)) {
        Say "  the server did not come back in $Seconds seconds, so it is stopped."
        Stop-Job $job -ErrorAction SilentlyContinue
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        return @{ Code = 124; Out = ""; Err = "the server did not come back in time" }
    }
    Receive-Job $job -ErrorAction SilentlyContinue | Out-Null
    Remove-Job $job -Force -ErrorAction SilentlyContinue

    # The code of the exit is read from the file of the job, and it is given back as a
    # number, so a comparison with zero always means something.
    $code = 125
    if (Test-Path $codeFile) {
        $text = (Get-Content $codeFile -Raw)
        if ($text -and $text.Trim()) { $code = [int]$text.Trim() }
    }
    $out = ""
    if (Test-Path $outFile) { $out = Get-Content $outFile -Raw }
    if ($null -eq $out) { $out = "" }
    $err = ""
    if (Test-Path $errFile) { $err = Get-Content $errFile -Raw }
    if ($null -eq $err) { $err = "" }

    return @{ Code = $code; Out = $out; Err = $err }
}

# A slow call of the print system of Windows, with a time.
#
# The print system can wait a long time on a machine where the spooler was just started, and
# a call that waits forever is a call that never comes back. So the call goes into a job of
# the PowerShell and the job is given a time.
# A job of the PowerShell does not see the variables of the run: the script is taken apart
# and put together again in the job. So every value that the work needs has to be given to
# the job with -ArgumentList.
function Invoke-WithTimeout([scriptblock]$Work, [int]$Seconds = 45, [object[]]$Arguments = @()) {
    $job = Start-Job -ScriptBlock $Work -ArgumentList $Arguments
    if (Wait-Job $job -Timeout $Seconds) {
        # The work can write more than one line, and every line comes back on its own. So
        # the lines are put back into one string, and the empty ones are left out.
        $lines = @(Receive-Job $job -ErrorAction SilentlyContinue)
        Remove-Job $job -Force -ErrorAction SilentlyContinue
        $value = ($lines | Where-Object { $null -ne $_ }) -join " "
        # The object itself is kept as well, because a caller that looks for a port or a
        # printer needs the thing and not the text of it.
        $object = $null
        foreach ($line in $lines) {
            if ($null -ne $line) { $object = $line; break }
        }
        return @{ Done = $true; Value = $value; Object = $object }
    }
    Stop-Job $job -ErrorAction SilentlyContinue
    Remove-Job $job -Force -ErrorAction SilentlyContinue
    return @{ Done = $false; Value = ""; Object = $null }
}

function Get-PortByName([string]$Name) {
    $answer = Invoke-WithTimeout {
        param($wanted)
        foreach ($p in @(Get-PrinterPort -ErrorAction SilentlyContinue)) {
            if ($p.Name -eq $wanted) { return $p }
        }
        return $null
    } 45 @($Name)
    if (-not $answer.Done) {
        Say "the call of the print system of Windows did not answer in time."
        return $null
    }
    # Nothing is given back when there is no port, because an empty text is not the same as
    # nothing, and a check that asks for the port would pass with an empty text.
    if (-not $answer.Object) { return $null }
    return $answer.Object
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

$script:ok = $true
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
        $script:ok = $false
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

    # The print spooler of Windows has to run, or the print system gives back nothing and
    # the list of the ports and the list of the printers are empty. On a fresh machine the
    # spooler is off, and that is the reason the run said the port was not there.
    $spooler = Get-Service -Name "Spooler" -ErrorAction SilentlyContinue
    if (-not $spooler) {
        Say "the print spooler of Windows is not on this machine."
        $script:ok = $false
        throw "the print spooler of Windows is not on this machine"
    }
    if ($spooler.Status -ne "Running") {
        Say "the print spooler of Windows is '$($spooler.Status)', it is started."
        try {
            Start-Service -Name "Spooler" -ErrorAction Stop
            Start-Sleep -Seconds 3
            $spooler = Get-Service -Name "Spooler"
            Say "the print spooler of Windows is now '$($spooler.Status)'."
        } catch {
            Say "the print spooler of Windows cannot be started: $($_.Exception.Message)"
            $script:ok = $false
            throw "the print spooler of Windows cannot be started"
        }
    } else {
        Say "the print spooler of Windows is running."
    }

    $portName = $outFile

    # The printers that are on the machine before the run are written down.
    #
    # The printer of the test is made by this run, and it is taken away at the end of it.
    # Every other printer has to be left alone. So the list of the printers is written down
    # before the run makes anything, and it is compared with the list at the end.
    $printersBefore = @(Get-Printer -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    Say "the machine has $($printersBefore.Count) printers before the run."

    # ---- the printer that the documents of PC2 are printed on ----------------
    #
    # There are two ways to run this, and the person chooses.
    #
    # The first way is the printer of the test: a printer that this run makes, on a port
    # that is a path to a file. The document that comes from PC2 is written into that file,
    # and the file is the proof that the document came out of the printer. The printer of
    # the test and its port are taken away at the end of the run.
    #
    # The second way is a printer of the person: one of the printers that are already on the
    # machine. The documents of PC2 are printed on it for real, on the paper of it. That
    # printer is never taken away, because it belongs to the person, and it is not changed
    # in any way. The proof is then the queue of the printer: the document goes in, and the
    # printer takes it away again.
    #
    # The variable $printerIsOurs says whether the printer of the run was made by the run.
    # Only a printer that the run made is taken away at the end of it.
    $printerIsOurs = $true
    $makeTestPrinter = $true
    $printerChoice = ""
    if ($ChoosePrinter) {
        Say ""
        Say "=================================================================="
        Say "  THE PRINTERS OF THIS MACHINE:"
        Say ""
        $printerList = @(Get-Printer -ErrorAction SilentlyContinue)
        for ($i = 0; $i -lt $printerList.Count; $i++) {
            $one = $printerList[$i]
            $driver = ""
            try { $driver = $one.DriverName } catch { }
            $queue = 0
            try { $queue = @(Get-PrinterJob -PrinterName $one.Name -ErrorAction SilentlyContinue).Count } catch { }
            Say ("    {0,2}. {1}    (driver: {2}, jobs in the queue: {3})" -f ($i + 1), $one.Name, $driver, $queue)
        }
        Say ""
        Say "  Type the number of the printer that the documents of PC2 are to be printed on."
        Say "  Type 0 for the printer of the test, that writes a PDF into a file."
        Say "  The printer of the person is NEVER taken away by this run."
        Say "=================================================================="
        Say ""
        $printerChoice = Read-Host "the printer for the documents of PC2"
        $printerChoice = "$printerChoice".Trim()
    }

    if ($printerChoice -ne "" -and $printerChoice -ne "0") {
        # A printer of the person is chosen.
        $chosen = $null
        if ($printerChoice -match "^[0-9]+$") {
            $number = [int]$printerChoice
            if ($number -ge 1 -and $number -le $printerList.Count) {
                $chosen = $printerList[$number - 1].Name
            } else {
                Say "there is no printer with the number $number."
                $script:ok = $false
                throw "the number of the printer is not good"
            }
        } else {
            foreach ($one in $printerList) {
                if ($one.Name -eq $printerChoice) { $chosen = $one.Name }
            }
            if (-not $chosen) {
                Say "there is no printer named '$printerChoice'."
                $script:ok = $false
                throw "the name of the printer is not good"
            }
        }
        $PrinterName = $chosen
        $printerIsOurs = $false
        $makeTestPrinter = $false
        Say ""
        Say "the documents of PC2 are printed on the printer '$PrinterName' of the person."
        Say "That printer is used as it is, and it is not taken away at the end of the run."
    } elseif ($NoTestPrinter) {
        # The printer of the test is not made, and the printer that is named is used.
        $printerIsOurs = $false
        $makeTestPrinter = $false
        Say "the documents of PC2 are printed on the printer '$PrinterName', and no printer of the test is made."
    } else {
        Say "the documents of PC2 are printed on the printer of the test '$PrinterName', that writes a PDF into a file."
    }

    # The port of the test and the printer of the test are only made when the printer of
    # the person was not chosen. When the printer of the person is used, nothing is made,
    # and nothing is taken away at the end of the run.
    if (-not $makeTestPrinter) {
        Say "no printer of the test and no port of the test are made, because the printer of the person is used."
        $portName = ""
    }

    # The port of the test is made again every time, and it is not used when it is already
    # there.
    #
    # The port is a path to a file of the print system of Windows. The file is deleted at
    # the end of a run, so a port that is left over points to a file that is not there any
    # more, and the print goes nowhere. So a port that is already there is taken away first,
    # and then it is made again, and the printer is made on the port that is really there.
    if ($makeTestPrinter) {
    $oldPort = Invoke-WithTimeout {
        param($wanted)
        Get-PrinterPort -Name $wanted -ErrorAction SilentlyContinue
    } 45 @($portName)
    if ($oldPort.Done -and $oldPort.Value) {
        Say "a port named '$portName' is already there, it is taken away and made again"
        Invoke-WithTimeout {
            param($wanted)
            Remove-PrinterPort -Name $wanted -ErrorAction SilentlyContinue
        } 45 @($portName) | Out-Null
        Start-Sleep -Milliseconds 500
    }

    $made = Invoke-WithTimeout {
            param($wanted)
            try {
                Add-PrinterPort -Name $wanted -ErrorAction Stop
                return "made"
            } catch {
                return "the port could not be made: $($_.Exception.Message)"
            }
        } 45 @($portName)
        if (-not $made.Done) {
            Say "the call of the print system of Windows did not answer in time."
            $script:ok = $false
        } else {
            Say "the port is made: $($made.Value)"
        }
    Start-Sleep -Milliseconds 700
    Check "the port of the test is made" ($null -ne (Get-PortByName $portName))
    if (-not (Get-PortByName $portName)) {
        Say "the port '$portName' is NOT in the list of the ports, so the printer of the test cannot be made."
        Say "The run needs administrator rights for this, and the print spooler of Windows has to run."
        Say "The ports that are there are:"
        $allPorts = Invoke-WithTimeout { @(Get-PrinterPort -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) } 45
        foreach ($one in ($allPorts.Value -split " ")) { if ($one) { Say "  $one" } }
        $script:ok = $false
        throw "the port of the test is not made"
    }

    $oldPrinter = Invoke-WithTimeout {
        param($wanted)
        Get-Printer -Name $wanted -ErrorAction SilentlyContinue
    } 45 @($PrinterName)
    if ($oldPrinter.Done -and $oldPrinter.Value) {
        Say "a printer named '$PrinterName' is already there, it is removed"
        Invoke-WithTimeout {
            param($wanted)
            Remove-Printer -Name $wanted -ErrorAction SilentlyContinue
        } 45 @($PrinterName) | Out-Null
    }
    $printerMade = $false
    $made = Invoke-WithTimeout {
        param($printer, $driver, $port)
        try {
            Add-Printer -Name $printer -DriverName $driver -PortName $port -ErrorAction Stop
            return "made"
        } catch {
            return "the printer could not be made: $($_.Exception.Message)"
        }
    } 45 @($PrinterName, "Microsoft Print To PDF", $portName)
    if (-not $made.Done) {
        Say "the call of the print system of Windows did not answer in time, so the printer of the test is not made."
        $script:ok = $false
    } else {
        Say "the printer '$PrinterName' is made on the file port: $($made.Value)"
        $printerMade = ($made.Value -eq "made")
    }
    Check "the printer of the test is made" $printerMade
    if (-not $printerMade) { throw "the printer of the test could not be made" }
    } # end of the making of the printer and the port of the test

    # ---- the data of the server ---------------------------------------------
    New-Item -ItemType Directory -Force -Path $DataFolder | Out-Null

    # Every call of the program gets a time. A call that does not come back in this time is
    # stopped, and the run goes on to its end.
    $script:serverExe = $server
    $script:serverFolder = $here
    $pinAnswer = Run-Server @("pin", "set", $Pin, "--data-dir", $DataFolder)
    foreach ($line in ($pinAnswer.Out -split "`r?`n")) { if ($line.Trim()) { Say "  $line" } }
    foreach ($line in ($pinAnswer.Err -split "`r?`n")) { if ($line.Trim()) { Say "  the server said: $line" } }
    Check "the PIN of the server is set" ($pinAnswer.Code -eq 0)
    if ($pinAnswer.Code -ne 0) {
        Say "the PIN could not be set. The code of the exit of the server is $($pinAnswer.Code)."
        $script:ok = $false
        throw "the PIN of the server could not be set"
    }
    Say "the PIN of the server is set"

    $profileAnswer = Run-Server @("profile", "add", "--name", $ProfileName, "--printer", $PrinterName, "--data-dir", $DataFolder)
    $profileOut = @($profileAnswer.Out -split "`r?`n")
    foreach ($line in $profileOut) { if ($line.Trim()) { Say "  $line" } }
    foreach ($line in ($profileAnswer.Err -split "`r?`n")) { if ($line.Trim()) { Say "  the server said: $line" } }
    if ($profileAnswer.Code -ne 0) {
        Say "the profile could not be made. The code of the exit of the server is $($profileAnswer.Code)."
    }
    $profileId = ""
    foreach ($line in $profileOut) {
        # The server says: "the profile '<id>' is added for the printer '<printer>'".
        if ($line -match "the profile '([^']+)' is added") { $profileId = $Matches[1] }
    }
    Check "the profile of the test is made" ([bool]$profileId)
    if (-not $profileId) {
        Say "the profile could not be read back."
        $script:ok = $false
        throw "the profile of the test could not be made"
    }
    Say "the id of the profile is $profileId"

    # ---- the server ----------------------------------------------------------
    $serverLog = Join-Path $ResultFolder "server.log"
    $serverErr = Join-Path $ResultFolder "server.err"
    Say "the server is started on the port $Port, and the discovery is on the port $DiscoveryPort"
    # The server is started with Start-Process and not with the .NET, because the server
    # keeps running and the run does not need the code of its exit. The window is hidden
    # only on Windows, where the option exists.
    $serverProcess = $null
    try {
        # The variable $IsWindows is only there in the PowerShell 6 and later, and this run
        # also goes on the PowerShell 5.1 of Windows.
        if ($env:OS -eq "Windows_NT") {
            $serverProcess = Start-Process -FilePath $server `
                -ArgumentList @("serve", "--data-dir", $DataFolder, "--port", "$Port", "--discovery-port", "$DiscoveryPort") `
                -RedirectStandardOutput $serverLog `
                -RedirectStandardError $serverErr `
                -PassThru -WindowStyle Hidden
        } else {
            $serverProcess = Start-Process -FilePath $server `
                -ArgumentList @("serve", "--data-dir", $DataFolder, "--port", "$Port", "--discovery-port", "$DiscoveryPort") `
                -RedirectStandardOutput $serverLog `
                -RedirectStandardError $serverErr `
                -PassThru
        }
    } catch {
        Say "the server cannot be started: $($_.Exception.Message)"
        $script:ok = $false
        throw "the server cannot be started"
    }
    if (-not $serverProcess) {
        Say "the server did not start."
        $script:ok = $false
        throw "the server did not start"
    }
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
        $script:ok = $false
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
    Say "=================================================================="
    Say "  THE SERVER IS RUNNING. THE DOCUMENT OF PC2 IS EXPECTED."
    Say ""
    Say "  The printer of the test on PC1 is: $PrinterName"
    Say ""
    if ($makeTestPrinter) {
        Say "  The document that comes from PC2 is written into the file:"
        Say "      $outFile"
        Say "  and it is watched here. When it is there, this window says so."
    } else {
        Say "  The document that comes from PC2 goes into the queue of the printer:"
        Say "      $PrinterName"
        Say "  and the queue is watched here. When the document is in it, this window says so."
        Say "  The printer prints it on paper."
    }
    Say "=================================================================="
    Say ""
    Say "The server is stopped with the key S, or with the keys Ctrl+C."
    if ($makeTestPrinter) {
        Say "The printer of the test and the port of it are taken away then, and the old data"
        Say "of the server is deleted, so the next run starts from nothing."
        Say "The document that came out of the printer is kept as 'the-document-of-pc2.pdf'."
    } else {
        Say "The printer of the person is NOT taken away. It belongs to you."
        Say "The old data of the server is deleted, so the next run starts from nothing."
    }

    # The run waits here for the person. The keys Ctrl+C set the flag of the stop, and the
    # loop sees it in the next moment. The loop is used and not `WaitForExit`, because that
    # call cannot be cut short with the keys.
    # The document of PC2 has to come out of the printer of the test as a PDF.
    #
    # The state of the job on the server says that the server took the document and printed
    # it. That is not the same thing as the document being on the paper of the printer. The
    # proof is the file itself: the port of the printer is a path to a file, and the driver
    # of the printer writes the PDF into that file. So the file is watched while the server
    # runs, and when it is there it is looked at: it has to be a PDF, and it has to have
    # some weight. A file of no weight is a file of nothing.
    $printedSeen = $false
    $printedSize = 0
    # The job that came into the queue of the printer of the person. It is the proof for
    # that way of running, because there is no file of a print there.
    $queueJobName = ""
    $queueJobSize = 0

    while (-not $serverProcess.HasExited) {
        if (-not $printedSeen) {
            if (-not $makeTestPrinter) {
                # The printer of the person. The proof is the queue of the printer: the
                # document of PC2 goes into it, and the printer takes it away again.
                $jobs = @()
                try { $jobs = @(Get-PrinterJob -PrinterName $PrinterName -ErrorAction SilentlyContinue) } catch { }
                if ($jobs.Count -gt 0) {
                    $job = $jobs[0]
                    $queueJobName = $job.Name
                    try { $queueJobSize = $job.Size } catch { }
                    $printedSeen = $true
                    Say ""
                    Say "THE DOCUMENT OF PC2 WENT INTO THE QUEUE OF THE PRINTER '$PrinterName'."
                    Say "The job is '$queueJobName' and it is $queueJobSize bytes."
                    Say "The printer takes it away by itself, so it may already be gone."
                    Say ""
                }
            }
            elseif (Test-Path $outFile) {
                $info = Get-Item $outFile -ErrorAction SilentlyContinue
                # The file is still being written for a moment. So the file is looked at
                # again in a second, and only then it is taken for the printed document.
                if ($info -and $info.Length -gt 0) {
                    Start-Sleep -Seconds 1
                    $info = Get-Item $outFile -ErrorAction SilentlyContinue
                    if ($info -and $info.Length -gt 0) {
                        $printedSeen = $true
                        $printedSize = $info.Length
                        Say ""
                        Say "THE DOCUMENT OF PC2 CAME OUT OF THE PRINTER. It is $($info.Length) bytes."
                        Say "The run goes on. The server is stopped with the key S."
                        Say ""
                    }
                }
            }
        }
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

    # ---- the document that came out of the printer ---------------------------
    #
    # The document of PC2 has to be on the paper of the printer of the test. The proof is
    # the file of the port of the printer: it has to be a PDF, and it has to have some
    # weight. A file of no weight is a file of nothing.
    #
    # The check is done here, right after the wait, and not in the cleaning up. The
    # cleaning up deletes the file of the port, so a check that is done after it would
    # never find the document and would never pass.
    $printedOk = $false
    if (-not $makeTestPrinter) {
        # The printer of the person.
        #
        # There is no file of a print here, because the printer of the person is a printer
        # of hardware. The proof is that the document went into its queue, and the queue is
        # empty again when the printer has taken the document.
        if ($queueJobName) {
            Say "the document of PC2 went into the queue of the printer '$PrinterName' as the job '$queueJobName'."
            Say "That is the proof that the document was given to the printer of the person."
            $printedOk = $true
        } else {
            Say "no document went into the queue of the printer '$PrinterName'."
        }
        Check "the document of PC2 comes out of the printer" $printedOk
    } else {
    if (-not $outFile) {
        Say "the run did not get as far as the printer of the test, so no document could come out of it."
    } elseif (-not (Test-Path $outFile)) {
        Say "the file of the port of the printer is NOT there. So no document came out of the printer."
    } else {
        $final = Get-Item $outFile -ErrorAction SilentlyContinue
        if (-not $final -or $final.Length -le 0) {
            Say "the file of the port of the printer is there, but it is empty."
        } else {
            $head = [System.IO.File]::ReadAllBytes($outFile)[0..4]
            $headText = [System.Text.Encoding]::ASCII.GetString($head)
            $isPdf = ($headText -like "%PDF*")
            Say "the file of the port of the printer is a PDF: $isPdf, and it is $($final.Length) bytes."
            $printedOk = ($isPdf -and $final.Length -gt 0)
        }
    }
    Check "the document of PC2 comes out of the printer as a PDF" $printedOk
    } # end of the check of the document that came out of the printer

} catch {
    Say "the run threw: $($_.Exception.Message)"
    $script:ok = $false
} finally {
    if ($serverProcess) {
        try { Stop-Process -Id $serverProcess.Id -Force -ErrorAction Stop } catch { }
    }
    # The cleaning up has a time too, or a print system that hangs keeps the run from its
    # end, and then the verdict is never said.
    # Only a printer that this run made is taken away. The printer of the person is used
    # as it is, and it stays on the machine. Taking it away would be a fault that the
    # person would notice at once, and it would break the machine of the person.
    if ($printerIsOurs) {
        $leftPrinter = Invoke-WithTimeout {
            param($wanted)
            Get-Printer -Name $wanted -ErrorAction SilentlyContinue
        } 45 @($PrinterName)
        if ($leftPrinter.Done -and $leftPrinter.Value) {
            Say "the printer '$PrinterName' is removed"
            Invoke-WithTimeout {
                param($wanted)
                Remove-Printer -Name $wanted -ErrorAction SilentlyContinue
            } 45 @($PrinterName) | Out-Null
        }
    } else {
        Say "the printer '$PrinterName' is the printer of the person, so it is NOT removed."
    }
    if ($portName) {
        # The call of the print system is made here and not through Get-PortByName, because a
        # job of the PowerShell cannot start a job of the PowerShell inside it.
        $leftPort = Invoke-WithTimeout {
            param($wanted)
            foreach ($p in @(Get-PrinterPort -ErrorAction SilentlyContinue)) {
                if ($p.Name -eq $wanted) { return $p }
            }
            return $null
        } 45 @($portName)
        if ($leftPort.Done -and $leftPort.Value) {
            Say "the port is removed"
            Invoke-WithTimeout {
                param($wanted)
                Remove-PrinterPort -Name $wanted -ErrorAction SilentlyContinue
            } 45 @($portName) | Out-Null
        }
    }

    # The document that came out of the printer is kept in a file of its own, with a name
    # that says what it is.
    #
    # The folder of the print is emptied at the end of a run, so the document is gone from
    # there. But the document is the proof of the whole run, and it has to be there to be
    # looked at, and to be sent to the person who reads the report. So a copy of it is made
    # in the folder of the result, and that copy is not deleted.
    if ($makeTestPrinter -and $outFile -and (Test-Path $outFile)) {
        $keepCopy = Join-Path $ResultFolder "the-document-of-pc2.pdf"
        try {
            Copy-Item -Path $outFile -Destination $keepCopy -Force -ErrorAction Stop
            Say "the document of PC2 is kept as '$keepCopy', so it can be looked at."
        } catch {
            Say "the document of PC2 could not be kept: $($_.Exception.Message)"
        }
    }

    # The old files of the last run go away, so the next run starts from nothing: the data
    # of the server with its certificate and its profiles, and the PDF of the test.
    if (-not $KeepData) {
        # The folder of the data of the server and the folder of the print of the test. The
        # SumatraPDF next to the script is not touched, because it is downloaded once and
        # used again by the next run.
        foreach ($folder in @($DataFolder, (Join-Path $ResultFolder "printed"))) {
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

    # ---- the printers of the user --------------------------------------------
    #
    # The run made one printer of its own and took it away again. Every other printer has
    # to be exactly as it was. So the list of the printers is compared with the list that
    # was written down before the run.
    # The list of the printers before the run is only there when the run got that far. When
    # it is not there, the check cannot pass: it would pass without a proof.
    if ($null -eq $printersBefore) {
        Say "the run did not write down the printers of the machine, so they cannot be compared."
        Check "the printers of the user are untouched" $false
    } else {
    $printersAfter = @(Get-Printer -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    $lostPrinters = @($printersBefore | Where-Object { $printersAfter -notcontains $_ })
    # The printer of the person was already there, so it is not a new printer. The printer
    # of the test was made by the run and is taken away by it, so it is not a new printer
    # either.
    $extraPrinters = @($printersAfter | Where-Object { $printersBefore -notcontains $_ -and $_ -ne $PrinterName })
    if ($lostPrinters.Count -eq 0 -and $extraPrinters.Count -eq 0) {
        Say "the printers of the user are untouched: $($printersAfter.Count) printers, the same as before the run."
    } else {
        if ($lostPrinters.Count -gt 0) { Say "the printers that are gone: $($lostPrinters -join ', ')" }
        if ($extraPrinters.Count -gt 0) { Say "the printers that are new: $($extraPrinters -join ', ')" }
    }
    Check "the printers of the user are untouched" ($lostPrinters.Count -eq 0 -and $extraPrinters.Count -eq 0)
    }

    # ---- the acceptance of S07 ------------------------------------------------
    #
    # The verdict of the run says whether the run went well. It does not say whether the
    # step of the project is done. The acceptance of S07 is a list of things that have to
    # be true on a real Windows, and this list says for every one of them whether this run
    # proved it.
    #
    # The two checks of this run that matter the most for the acceptance are the two that
    # were missing before: the document has to come out of the printer as a PDF, and the
    # printers of the user have to be untouched. Without them the run said PASSED while it
    # had proved nothing about the print itself.
    $done = @($script:checks | Where-Object { $_.Passed } | Select-Object -ExpandProperty Name)
    Say ""
    Say "the acceptance of S07, and what this run proved of it:"
    if ($done -contains "the document of PC2 comes out of the printer as a PDF") {
        Say "  yes  the document of PC2 really comes out of the printer of PC1 as a PDF"
    } elseif ($done -contains "the document of PC2 comes out of the printer") {
        Say "  yes  the document of PC2 really went into the queue of the printer '$PrinterName' of the person"
    } else {
        Say "  no   the document of PC2 does NOT come out of the printer of PC1"
    }
    if ($done -contains "the printers of the user are untouched") {
        Say "  yes  the printers of the user are left alone by the run of PC1"
    } else {
        Say "  no   the printers of the user are NOT left alone by the run of PC1"
    }
    Say "  no   a print from Word and from a browser (this run prints with SumatraPDF)"
    Say "  no   two profiles at the same time (this run uses one profile)"
    Say "  no   the service that starts by itself after a restart (this run starts it by hand)"
    Say "  no   the same on Win10 and on Win11 (this run is on one version of Windows only)"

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
    if ($script:ok -and $failed.Count -eq 0) {
        Say "the result is: PASSED"
    } else {
        Say "the result is: FAILED"
    }
    Say "the end of the run"
}
