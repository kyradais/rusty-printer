<#
.SYNOPSIS
    S02 spike: one command. Starts the listener, installs the printer, prints,
    collects everything and writes a zip.

.DESCRIPTION
    Run this in an ELEVATED PowerShell, in the folder that holds spike.exe:

        .\run-spike.ps1

    It does all of this:
      1. checks the machine (Windows features, IPP driver, spooler, port)
      2. starts spike.exe in the background
      3. tries the four install methods of BLUEPRINT 5.6 until one works
      4. prints a test page to the printer, and sends a test job over IPP
      5. stops the spike
      6. writes everything into .\result\ and zips it into .\result.zip

    Nothing has to be copied by hand afterwards: send me result.zip.

.PARAMETER Port
    The TCP port of the loopback listener. Default 47633.

.PARAMETER SkipPrint
    Do not print the test page (only useful when the printer is not there).

.EXAMPLE
    .\run-spike.ps1
    .\run-spike.ps1 -Port 47634
#>
[CmdletBinding()]
param(
    [int]$Port = 47633,
    [switch]$SkipPrint
)

$ErrorActionPreference = "Continue"
$ProgressPreference = "SilentlyContinue"

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$resultDir = Join-Path $here "result"
$spoolDir = Join-Path $resultDir "spool"
$logFile = Join-Path $resultDir "spike.log"
$exe = Join-Path $here "spike.exe"

function Write-Step($text) {
    Write-Host ""
    Write-Host "==> $text" -ForegroundColor Cyan
}

function Write-Note($text) {
    Write-Host "    $text"
}

# ---------------------------------------------------------------- clean start
if (Test-Path $resultDir) {
    Remove-Item $resultDir -Recurse -Force
}
New-Item -ItemType Directory -Path $resultDir -Force | Out-Null
New-Item -ItemType Directory -Path $spoolDir -Force | Out-Null

# --------------------------------------------------------------- the report
$report = New-Object System.Collections.Generic.List[string]
function Add-Report($text) {
    Write-Host "    $text"
    $report.Add($text) | Out-Null
}

Write-Step "1/7 the machine"
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
Add-Report "os:            $([System.Environment]::OSVersion.VersionString)"
Add-Report "build:         $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuild)"
Add-Report "name:          $env:COMPUTERNAME"
Add-Report "is admin:      $isAdmin"
Add-Report "date:          $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
if (-not $isAdmin) {
    Add-Report "WARNING: not elevated. The printer install will probably fail. Close this window, right click PowerShell, 'Run as administrator'."
}

foreach ($feature in @("Printing-Foundation-Features", "Printing-PrintToPDFServices-Features", "Printing-Foundation-InternetPrinting-Client")) {
    $state = Get-WindowsOptionalFeature -Online -FeatureName $feature -ErrorAction SilentlyContinue
    if ($state) {
        Add-Report ("optional feature {0,-45} {1}" -f $feature, $state.State)
    } else {
        Add-Report ("optional feature {0,-45} <unknown>" -f $feature)
    }
}

$ippDrivers = Get-PrinterDriver -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "*IPP*" }
if ($ippDrivers) {
    $ippDrivers | ForEach-Object { Add-Report "IPP driver:      $($_.Name)" }
} else {
    Add-Report "IPP driver:      NONE FOUND"
}

$spooler = Get-Service -Name Spooler -ErrorAction SilentlyContinue
Add-Report "spooler:       $(if ($spooler) { $spooler.Status } else { 'not there' })"

# ------------------------------------------------------------ the listener
Write-Step "2/7 the listener"
if (-not (Test-Path $exe)) {
    Add-Report "FATAL: spike.exe is not next to this script"
    $report | Set-Content -Path (Join-Path $resultDir "report.txt") -Encoding UTF8
    Write-Host ""
    Write-Host "spike.exe is missing next to this script." -ForegroundColor Red
    exit 1
}

# No -WindowStyle: it is not supported everywhere, and the console of a
# background process does not bother anybody.
$spike = Start-Process -FilePath $exe `
    -ArgumentList @("--port", $Port, "--spool", $spoolDir, "--log", $logFile) `
    -PassThru -RedirectStandardOutput (Join-Path $resultDir "spike-stdout.txt") `
    -RedirectStandardError (Join-Path $resultDir "spike-stderr.txt")
Add-Report "spike pid:     $($spike.Id)"

# The check must not depend on a cmdlet that may be missing, so it tries the
# TCP connection itself first and falls back to the port table.
$listenerReady = $false
for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Milliseconds 250
    try {
        $probe = New-Object System.Net.Sockets.TcpClient
        $probe.Connect("127.0.0.1", $Port)
        $probe.Close()
        $listenerReady = $true
        break
    } catch {
        continue
    }
}
if ($listenerReady) {
    Add-Report "listener:      up on 127.0.0.1:$Port"
} else {
    Add-Report "listener:      DID NOT START (is the port $Port already in use?)"
}

# ------------------------------------------------------- install the printer
Write-Step "3/7 the printer"
$printerName = "rusty-spike"
$installed = $false
$installedBy = ""

# The printers of the earlier runs stay behind, and then the check below finds
# one of them and stops the loop. They all go first.
Write-Note "removing the printers of the earlier runs"
Get-Printer -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "rusty-spike*" -or $_.Name -like "rusty-printer spike*" } |
    ForEach-Object {
        Write-Note "removing $($_.Name)"
        Remove-Printer -Name $_.Name -ErrorAction SilentlyContinue
    }
Get-PrinterPort -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "rusty-spike*" } |
    ForEach-Object {
        Remove-PrinterPort -Name $_.Name -ErrorAction SilentlyContinue
    }

# The order follows what the runs on Windows proved.
#
# Method 2 is the winner: a Standard TCP/IP port with the Microsoft IPP Class
# Driver. The requests of the "Internet Print Provider" arrived at the listener
# over exactly that port, so the driver speaks HTTP over the socket.
#
# Method 5 makes an Internet Port, which needs the Internet Printing Client
# feature. On the machine of the run that feature was not installed, so the
# port could not be created.
#
# Method 1 takes a UNC share name and never a url, so it always fails.
# Method 4 is method 2 with other host names. Method 3 needs the same feature
# as method 5 and asks a dialog, so it comes last.
$methods = @(
    @{ Name = "method2 Add-PrinterPort + Add-Printer"; Script = "install-method2-add-printerport.ps1" },
    @{ Name = "method5 the Internet Port"; Script = "install-method5-ipp-port.ps1" },
    @{ Name = "method4 the host names"; Script = "install-method4-hostnames.ps1" },
    @{ Name = "method1 Add-Printer -ConnectionName"; Script = "install-method1-add-printer.ps1" },
    @{ Name = "method3 printui.dll"; Script = "install-method3-printui.ps1" }
)

foreach ($method in $methods) {
    $scriptPath = Join-Path $here $method.Script
    if (-not (Test-Path $scriptPath)) { continue }
    Write-Note "trying $($method.Name)"

    # The arguments must be bound by name. Splatting an array would pass the
    # text "-Port" as the value of the first parameter, so the script would run
    # with the wrong values and print its error instead of doing its work.
    $params = @{ Port = $Port }
    if ($method.Script -eq "install-method5-ipp-port.ps1") {
        $params.Path = "/ipp/print"
    }
    $output = & $scriptPath @params 2>&1 | Out-String
    Add-Report ""
    Add-Report "--- $($method.Name) ---"
    $output.TrimEnd() -split "`r?`n" | ForEach-Object { Add-Report "  $_" }

    # Only the printer of this method counts. An older printer with a similar
    # name from an earlier method must not stop the loop.
    #
    # The printer on the port of the listener comes first: a printer on
    # another port cannot reach it.
    $candidates = Get-Printer -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "rusty-printer spike*" -or $_.Name -like "rusty-spike*" }
    $candidate = $null
    foreach ($one in $candidates) {
        $onePort = Get-PrinterPort -Name $one.PortName -ErrorAction SilentlyContinue
        if ($onePort -and $onePort.PortNumber -eq $Port) { $candidate = $one; break }
    }
    if (-not $candidate) {
        $candidate = $candidates |
            Sort-Object -Property Name |
            Select-Object -First 1
    }
    if (-not $candidate) { continue }

    # The port has to reach the listener. Two kinds of port do that:
    # an Internet Port, whose name is the url, and a Standard TCP/IP port with
    # the Microsoft IPP Class Driver, because that driver speaks HTTP over the
    # socket. The run on Windows proved the second one: the requests of the
    # "Internet Print Provider" arrived over the TCP port.
    $portName = $candidate.PortName
    # The ports are read by enumeration: Get-PrinterPort -Name returns an
    # object whose PortNumber and Protocol are empty in PowerShell 5.1, and the
    # check of the port can never work with those.
    $allPorts = Get-PrinterPort -ErrorAction SilentlyContinue
    $port = $allPorts | Where-Object { $_.Name -eq $portName } | Select-Object -First 1
    $monitor = if ($port -and $port.PortMonitor) { $port.PortMonitor } else { "" }
    if (-not $monitor) {
        # PowerShell 5.1 leaves the property empty, so the port is read through
        # CIM, which always has it.
        try {
            $cimPort = Get-CimInstance -Namespace ROOT/StandardCimv2 -ClassName MSFT_PrinterPort `
                -Filter "Name = '$portName'" -ErrorAction Stop
            if ($cimPort) { $monitor = $cimPort.PortMonitor }
        } catch {
            $monitor = ""
        }
    }
    if (-not $monitor) { $monitor = "<not filled in>" }
    $protocol = if ($port -and $port.Protocol) { $port.Protocol } else { "<not filled in>" }
    $portNumber = if ($port -and $port.PortNumber) { $port.PortNumber } else { "<none>" }
    $portAddress = if ($port -and $port.PrinterHostAddress) { $port.PrinterHostAddress } else { "<none>" }

    $isInternetPort = ($monitor -eq "Internet Port") -or
                      ($portName -like "http://*" -or $portName -like "https://*")
    # The port of the listener is the one on the loopback address and on the
    # port number of the spike, with a driver that speaks IPP.
    $isTcpPortWithIppDriver = ($portNumber -eq $Port) -and
                              ($candidate.DriverName -like "*IPP*")
    $reachesTheListener = $isInternetPort -or $isTcpPortWithIppDriver

    # The Internet Port needs the Internet Printing Client feature. Without it
    # the port cannot be created at all, so the method is pointless.
    if ($isInternetPort -and -not (Test-Path "$env:SystemRoot\System32\ippmon.dll")) {
        Add-Report "  the Internet Printing Client feature is missing, so an Internet Port cannot work"
        continue
    }

    Add-Report "  the printer is on the port '$portName' (monitor: $monitor, protocol: $protocol, number: $portNumber, address: $portAddress)"
    Add-Report "  the driver is '$($candidate.DriverName)'"
    if (-not $reachesTheListener) {
        Add-Report "  that port does not reach the listener, so this method is skipped"
        continue
    }

    $installed = $true
    $installedBy = $method.Name
    $printerName = $candidate.Name
    break
}

if ($installed) {
    Add-Report ""
    Add-Report "PRINTER INSTALLED: $printerName (by $installedBy)"
} else {
    Add-Report ""
    Add-Report "PRINTER NOT INSTALLED with an IPP port by any method"
}

# -------------------------------------------------------------- the printing
Write-Step "4/7 the printing"
if (-not $SkipPrint -and $installed) {
    try {
        Add-Type -AssemblyName System.Drawing -ErrorAction Stop
        $doc = New-Object System.Drawing.Printing.PrintDocument
        $doc.PrinterSettings.PrinterName = $printerName
        $doc.DocumentName = "rusty-spike-test"
        $doc.PrintController = New-Object System.Drawing.Printing.StandardPrintController
        $doc.Print()
        Add-Report "print page:    sent to $printerName through the Windows spooler"
    } catch {
        Add-Report "print page:    FAILED - $($_.Exception.Message)"
    }

    # The state of the job says whether the spooler really sent it. A job that
    # stays in the queue means the printer never answered.
    Start-Sleep -Seconds 3
    $job = Get-PrintJob -PrinterName $printerName -ErrorAction SilentlyContinue |
        Sort-Object -Property ID -Descending |
        Select-Object -First 1
    if ($job) {
        Add-Report "print job:     id $($job.ID), status '$($job.JobStatus)', size $($job.Size) bytes"
        if ($job.JobStatus -notmatch "Completed") {
            Add-Report "print job:     NOT completed - the spooler could not send it"
        }
    } else {
        Add-Report "print job:     no job in the queue (it was sent and is done)"
    }
} elseif ($SkipPrint) {
    Add-Report "print page:    skipped"
} else {
    Add-Report "print page:    skipped, no printer"
}

Write-Step "5/7 a job straight over IPP"
$sendScript = Join-Path $here "send-test-job.ps1"
if (Test-Path $sendScript) {
    $output = & $sendScript -Port $Port 2>&1 | Out-String
    $output.TrimEnd() -split "`r?`n" | ForEach-Object { Add-Report "  $_" }
} else {
    Add-Report "  send-test-job.ps1 is missing"
}

Start-Sleep -Seconds 2

# ---------------------------------------------------------------- the log
Write-Step "6/7 the log"
if (Test-Path $logFile) {
    $logText = Get-Content $logFile -Raw
    Copy-Item $logFile (Join-Path $resultDir "spike.log") -Force
    Add-Report "the log is in result\spike.log"
    Write-Host ""
    Write-Host "----- the log -----" -ForegroundColor Yellow
    Write-Host $logText
    Write-Host "----- end of the log -----" -ForegroundColor Yellow
} else {
    Add-Report "no log file was written - the listener probably did not start"
    Add-Report "try it by hand: .\spike.exe --port $Port --spool .\spool --log .\spike.log"
}

# ------------------------------------------------------------ the spool
Write-Step "7/7 the spool"
$spooled = Get-ChildItem $spoolDir -ErrorAction SilentlyContinue
if ($spooled) {
    $spooled | ForEach-Object { Add-Report "spooled: $($_.Name)  $($_.Length) bytes" }
} else {
    Add-Report "spooled:       nothing arrived"
}

# the printers and the ports, for the record
$printerList = Get-Printer -ErrorAction SilentlyContinue |
    Select-Object Name, DriverName, PortName, PrinterStatus |
    Format-Table -AutoSize | Out-String
$portList = Get-PrinterPort -ErrorAction SilentlyContinue |
    Select-Object Name, PrinterHostAddress, PortNumber, Protocol |
    Format-Table -AutoSize | Out-String
Set-Content -Path (Join-Path $resultDir "printers.txt") -Value $printerList -Encoding UTF8
Set-Content -Path (Join-Path $resultDir "ports.txt") -Value $portList -Encoding UTF8
$report | Set-Content -Path (Join-Path $resultDir "report.txt") -Encoding UTF8

# ------------------------------------------------------------- stop the spike
if ($spike -and -not $spike.HasExited) {
    Stop-Process -Id $spike.Id -Force -ErrorAction SilentlyContinue
}
Add-Report ""
Add-Report "the spike was stopped"

# ------------------------------------------------------------- the zip
$zipPath = Join-Path $here "result.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path (Join-Path $resultDir "*") -DestinationPath $zipPath -Force

Write-Step "done"
Write-Host "    result folder: $resultDir" -ForegroundColor Green
Write-Host "    zip:           $zipPath" -ForegroundColor Green
Write-Host "    size:          $((Get-Item $zipPath).Length) bytes" -ForegroundColor Green
Write-Host ""
Write-Host "Send result.zip back. That is all I need." -ForegroundColor Green
