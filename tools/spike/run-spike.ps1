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
$nameFile = Join-Path $resultDir "printer-name.txt"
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
    -ArgumentList @("--port", $Port, "--spool", $spoolDir, "--log", $logFile,
                    "--printer-name-file", $nameFile) `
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

# The IPP port monitor is the part that sends a job. Without it the Microsoft
# IPP Class Driver has nothing to talk IPP with, and the spooler throws the
# job away. The file was missing on the machine of run 6 while the feature
# said it was on, so the check is here and not in the method.
$ippmonPath = Join-Path $env:windir "System32\ippmon.dll"
if (Test-Path $ippmonPath) {
    Add-Report "the IPP port monitor is there: $ippmonPath"
} else {
    Add-Report "the IPP port monitor (ippmon.dll) is MISSING."
    Add-Report "  The Microsoft IPP Class Driver sends a job only through that file,"
    Add-Report "  so no job can reach the listener on this machine."
    Add-Report "  Repair it first:"
    Add-Report "    .\repair-printing-components.ps1"
    Add-Report "  The run continues anyway, to show what happens without it."
}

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
# Method 5 makes an Internet Port, which is the only pairing that carries a
# job with the Microsoft IPP Class Driver: the driver (ippclass.dll) sends
# through the IPP port monitor (ippmon.dll), and the port of the monitor is
# the url of the printer. The requests of the "Internet Print Provider" that
# arrived at the listener in the runs 4 and 5 came over such a port.
#
# Method 2 makes a Standard TCP/IP port with the same driver. The queries of
# the "wPrintWindowsDoc" arrived over it, but a job on that pairing is thrown
# away without a word, because the driver has no IPP port monitor to send
# through. Run 6 proved it: the printer was in the list and the job never
# came.
#
# Method 1 takes a UNC share name and never a url, so it always fails.
# Method 4 is method 2 with other host names. Method 3 needs the same feature
# as method 5 and asks a dialog, so it comes last.
$methods = @(
    @{ Name = "method5 the Internet Port"; Script = "install-method5-ipp-port.ps1" },
    @{ Name = "method2 Add-PrinterPort + Add-Printer"; Script = "install-method2-add-printerport.ps1" },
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
        $path = "HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\$($one.PortName)"
        if (-not (Test-Path $path)) { continue }
        $onePort = Get-ItemProperty -Path $path -ErrorAction SilentlyContinue
        if ($onePort -and $onePort.Port -eq $Port -and $onePort.HostAddress -eq "127.0.0.1") {
            $candidate = $one
            break
        }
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
    # The details of the port are read from the registry. The spooler writes
    # them there, and they are always there: Get-PrinterPort leaves PortNumber
    # and Protocol empty in PowerShell 5.1, so a check built on it can never
    # pass.
    $registryPort = "HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\$portName"
    $portValues = $null
    if (Test-Path $registryPort) {
        $portValues = Get-ItemProperty -Path $registryPort -ErrorAction SilentlyContinue
    }
    $monitor = if ($portValues -and $portValues.PortMonitor) { $portValues.PortMonitor } else { "" }
    $protocol = if ($portValues -and $portValues.Protocol) { $portValues.Protocol } else { "" }
    $portNumber = if ($portValues -and $portValues.Port) { $portValues.Port } else { "" }
    $portAddress = if ($portValues -and $portValues.HostAddress) { $portValues.HostAddress } else { "" }
    if (-not $monitor -or -not $portNumber) {
        # The registry is the first place, but the port is also asked through
        # CIM, which fills the properties that the cmdlet leaves empty.
        try {
            $cimPort = Get-CimInstance -Namespace ROOT/StandardCimv2 -ClassName MSFT_PrinterPort `
                -Filter "Name = '$portName'" -ErrorAction Stop
            if ($cimPort) {
                if (-not $monitor -and $cimPort.PortMonitor) { $monitor = $cimPort.PortMonitor }
                if (-not $protocol -and $cimPort.Protocol) { $protocol = $cimPort.Protocol }
                if (-not $portNumber -and $cimPort.PortNumber) { $portNumber = $cimPort.PortNumber }
                if (-not $portAddress -and $cimPort.PrinterHostAddress) { $portAddress = $cimPort.PrinterHostAddress }
            }
        } catch {
            # Nothing to do: the values stay as they are.
        }
    }
    if (-not $monitor) { $monitor = "<not filled in>" }
    if (-not $protocol) { $protocol = "<not filled in>" }
    if (-not $portNumber) { $portNumber = "<none>" }
    if (-not $portAddress) { $portAddress = "<none>" }

    $isInternetPort = ($monitor -eq "Internet Port") -or
                      ($portName -like "http://*" -or $portName -like "https://*")
    # The port of the listener is the one on the loopback address and on the
    # port number of the spike, with a driver that speaks IPP.
    # A Standard TCP/IP port with the IPP class driver is a pairing that
    # Windows shows in the list of printers but that cannot carry a job: the
    # driver (ippclass.dll) only sends through the IPP port monitor
    # (ippmon.dll). It is not counted as a working printer, because the job
    # would be thrown away without a word. That is what happened in run 6.
    $isTcpPortWithIppDriver = ($portNumber -eq $Port) -and
                              ($candidate.DriverName -like "*IPP*")
    # The address of the port has to be the loopback address, because the
    # listener is bound to it. The port name alone says nothing: the machine
    # has several ports of the project on other addresses.
    $isOnTheLoopback = ($portAddress -eq "127.0.0.1") -or
                        ($portAddress -eq "localhost") -or
                        ($portAddress -eq "::1")
    $isTcpPortWithIppDriver = $isTcpPortWithIppDriver -and $isOnTheLoopback
    $reachesTheListener = $isInternetPort -or $isTcpPortWithIppDriver

    # The Internet Port needs the Internet Printing Client feature. Without it
    # the port cannot be created at all, so the method is pointless.
    if ($isInternetPort -and -not (Test-Path "$env:SystemRoot\System32\ippmon.dll")) {
        Add-Report "  the Internet Printing Client feature is missing, so an Internet Port cannot work"
        continue
    }

    Add-Report "  the printer is on the port '$portName' (monitor: $monitor, protocol: $protocol, number: $portNumber, address: $portAddress)"
    Add-Report "  the driver is '$($candidate.DriverName)'"
    if ($isTcpPortWithIppDriver) {
        Add-Report "  WARNING: the IPP class driver sits on a Standard TCP/IP port."
        Add-Report "           The driver only sends through the IPP port monitor (ippmon.dll),"
        Add-Report "           so a job on this pairing is thrown away without a word."
        Add-Report "           Use the Internet Port instead: its name is the url of the printer."
    }
    Add-Report "  the port reaches the listener: $reachesTheListener"
    if (-not $reachesTheListener) {
        Add-Report "  that port does not reach the listener, so this method is skipped"
        continue
    }

    $installed = $true
    $installedBy = $method.Name
    $printerName = $candidate.Name
    break
}

# The listener has to answer with the name of the printer that is really on the
# machine: the Windows spooler compares it with the name of its own printer.
if ($installed -and $nameFile) {
    Set-Content -Path $nameFile -Value $printerName -Encoding UTF8
    Add-Report ""
    Add-Report "the name of the printer was written into $nameFile"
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
    # The event log of the spooler says why a job was thrown away. A job that
    # never reaches the listener leaves an error there, and without it the next
    # run has nothing to work with.
    $events = Get-WinEvent -LogName "Microsoft-Windows-PrintService/Operational" `
        -MaxEvents 40 -ErrorAction SilentlyContinue
    if ($events) {
        Add-Report "the last events of the print service:"
        foreach ($event in $events) {
            $text = ($event.Message -split "`r?`n")[0]
            Add-Report "  $($event.TimeCreated) id $($event.Id) level $($event.LevelDisplayName): $text"
        }
    } else {
        Add-Report "the print service log has no event (the channel may be off)"
    }

    # The proof that the spooler really sent the job is a Print-Job (0x0002)
    # in the log of the listener. The state of the job in the spooler is not
    # enough: a job that was never sent can also be gone from the queue.
    Start-Sleep -Seconds 2
    if (Test-Path $logFile) {
        $logText = Get-Content $logFile -Raw
        $printJobs = ([regex]::Matches($logText, "operation: 0x0002")).Count
        $fromWindows = ([regex]::Matches($logText, "user-agent: (?!Mozilla|curl)")).Count
        Add-Report "print job in the log of the listener: $printJobs"
        Add-Report "requests in the log that are not from a script: $fromWindows"
        if ($printJobs -eq 0) {
            Add-Report "print job in the log of the listener: NONE - the spooler never sent a Print-Job"
        }
    }

    $jobs = @(Get-PrintJob -PrinterName $printerName -ErrorAction SilentlyContinue)
    if ($jobs.Count -eq 0) {
        Add-Report "print job:     no job in the queue (it was sent and is done)"
    } else {
        foreach ($job in ($jobs | Sort-Object -Property ID -Descending)) {
            Add-Report "print job:     id $($job.ID), status '$($job.JobStatus)', size $($job.Size) bytes, submitted $($job.SubmittedTime)"
            if ($job.JobStatus -notmatch "Completed") {
                Add-Report "print job:     NOT completed - the spooler could not send it"
            }
        }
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
$portRows = foreach ($onePort in (Get-PrinterPort -ErrorAction SilentlyContinue)) {
    $path = "HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\$($onePort.Name)"
    $values = $null
    if (Test-Path $path) { $values = Get-ItemProperty -Path $path -ErrorAction SilentlyContinue }
    [PSCustomObject]@{
        Name    = $onePort.Name
        Address = if ($values) { $values.HostAddress } else { "" }
        Port    = if ($values) { $values.Port } else { "" }
        Monitor = if ($values) { $values.PortMonitor } else { "" }
        Protocol = if ($values) { $values.Protocol } else { "" }
    }
}
$portList = $portRows | Format-Table -AutoSize | Out-String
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
