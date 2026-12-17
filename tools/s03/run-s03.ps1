# The manual test of the print backend (S03)
#
# It runs the real backend on a real Windows machine: it lists the printers, prints a PDF
# through SumatraPDF, and checks that the PDF came out.
#
# The printer "Microsoft Print to PDF" of Windows 10 and 11 asks for the name of the file
# every time, so the test makes a printer of its own on a file port, prints to that one, and
# removes it afterwards. The printer of Windows is never touched. That is the same way the
# Plan C spike worked (docs/SPIKE-C-RESULTS.md).
#
# Everything is written to the result folder as the run goes on, so a crash still leaves
# something behind.

param(
    # The folder the result is written to.
    [string]$ResultFolder = "C:\rusty-s03\result",
    # Where SumatraPDF.exe is. When it is empty the script looks for it next to the exe and
    # then on the PATH.
    [string]$Sumatra = "",
    # The file to print. When it is empty a small PDF is made.
    [string]$Document = "",
    # The name of a real printer to print to as well, to prove the duplex on a printer that
    # really has it. When it is empty this part is skipped.
    [string]$RealPrinter = ""
)

$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$report = Join-Path $ResultFolder "report.txt"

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

Say "the manual test of the print backend starts"

$portName = ""
$printerWasChanged = $false
$testPrinter = ""

try {
    # ---- what the machine is -------------------------------------------------
    $os = Get-CimInstance Win32_OperatingSystem
    Say "Windows $($os.Version) build $($os.BuildNumber), $([Environment]::UserName)"

    $scriptFolder = Split-Path -Parent $MyInvocation.MyCommand.Path
    $cli = Join-Path $scriptFolder "rusty-cli.exe"
    if (-not (Test-Path $cli)) {
        Say "rusty-cli.exe is not next to this script. The test cannot run."
        exit 1
    }
    Say "the command line is $cli"

    # ---- SumatraPDF ----------------------------------------------------------
    # SumatraPDF is not in the package, because it is GPLv3 and this project is Apache-2.0.
    # So the test gets it itself, from the site of the author, and checks the hash of the
    # file before it uses it.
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
        Say "SumatraPDF could not be found. Put SumatraPDF.exe next to rusty-cli.exe, or give the path with -Sumatra."
    }

    # ---- the printers --------------------------------------------------------
    Say "the printers of the machine:"
    # The error of the program is kept apart from its answer. When the two are mixed, the
    # error line comes in the way of the JSON, and the JSON cannot be read at all.
    $stderrFile = Join-Path $ResultFolder "rusty-cli-printers.err"
    $printersRaw = & $cli printers --json 2> $stderrFile
    $printersErr = ""
    if (Test-Path $stderrFile) { $printersErr = (Get-Content $stderrFile -Raw) }
    Add-Content -Path $report -Value ($printersRaw | Out-String)
    if ($printersErr) { Add-Content -Path $report -Value ("the program said: " + $printersErr) }
    $printersRaw | ForEach-Object { Say "  $_" }
    if ($printersErr) { Say ("  the program said: {0}" -f $printersErr.Trim()) }

    $names = @()
    try {
        $parsed = $printersRaw | ConvertFrom-Json
        if ($parsed.printers) {
            foreach ($pr in $parsed.printers) {
                $names += $pr.name
                $paper = @($pr.paper_sizes) -join ", "
                if (-not $paper) { $paper = "(none reported)" }
                $duplex = "no"
                if ($pr.duplex_supported) { $duplex = "yes" }
                Say ("  printer: {0} | driver: {1} | paper: {2} | duplex: {3} | port: {4}" -f `
                    $pr.name, $pr.driver, $paper, $duplex, $pr.port)
                # When nobody answered the question of what the printer can do, the reason is
                # written down. Without it there is only a guess.
                if ($pr.abilities_error) {
                    Say ("    the print system did not answer: {0}" -f $pr.abilities_error)
                }
                # SumatraPDF gives up on a printer when the print system does not give the same
                # count for the papers, the names and the sizes. Nothing is printed then.
                if ($pr.counts_agree -eq $false) {
                    Say ("    SumatraPDF would print nothing for this printer: the counts of the papers, the names and the sizes are not the same")
                }
            }
        }
    } catch {
        Say "the list of the printers could not be read: $($_.Exception.Message)"
    }
    Say "the printers are: $($names -join ', ')"

    # The printer of the test is made further down, on a file port, so no printer of
    # Windows has to be picked here.

    # ---- the printer on a file port -----------------------------------------
    # The printer is put on a file port, so the PDF lands in a file with a name that is known,
    # and the spooler does not ask anything.
    $printFolder = Join-Path $ResultFolder "printed"
    New-Item -ItemType Directory -Force -Path $printFolder | Out-Null
    $outFile = Join-Path $printFolder "printed.pdf"
    if (Test-Path $outFile) { Remove-Item $outFile -Force }

    # A printer of its own is made on the file port, instead of moving the printer of
    # Windows. Two reasons: the printer of Windows is not ours to change, and the way the
    # Plan C spike made a printer (Add-Printer with a file port) is the way that is proven.
    $driverName = "Microsoft Print To PDF"
    $driver = Get-PrinterDriver -Name $driverName -ErrorAction SilentlyContinue
    if (-not $driver) {
        Say "the driver '$driverName' is not installed."
        $all = @(Get-PrinterDriver -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
        Say "the drivers of this machine ($($all.Count)): $($all -join ', ')"
        Say "the test cannot run without that driver."
        exit 1
    }
    Say "the driver is there: $($driver.Name)"

    # Get-PrinterPort -Name is not reliable for the ports we make: the name is a path with
    # backslashes, and the lookup comes back empty even though the port is really there.
    # So the ports are listed and the name is compared in the script. This is what the
    # Plan C spike found (docs/SPIKE-C-RESULTS.md, run 1).
    function Get-PortByName([string]$Name) {
        try {
            $all = @(Get-PrinterPort -ErrorAction SilentlyContinue)
            foreach ($p in $all) {
                if ($p.Name -eq $Name) { return $p }
            }
        } catch { }
        return $null
    }

    # The port of the printer has to be a path that exists, so the folder is made first.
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

    # The port takes a moment to appear, so it is looked for once more.
    Start-Sleep -Milliseconds 700
    if (-not (Get-PortByName $portName)) {
        Say "the port is NOT in the list of the ports, so the test cannot run."
        exit 1
    }
    Say "the port is there: $portName"

    # The printer of the test. An old one of an earlier run is removed first, because
    # Windows refuses two printers with one name.
    $testPrinter = "rusty-s03-test"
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

    # The printer of the test is the one that is printed to, not the printer of Windows.
    $Printer = $testPrinter
    Say "the printer to print to is now: $Printer"

    # ---- the document --------------------------------------------------------
    if (-not $Document) {
        $Document = Join-Path $ResultFolder "test.pdf"
        # A small PDF with one page of A4, made here so the test needs nothing else.
        # The table of the offsets is written out. A PDF without one can be repaired by a
        # reader, but SumatraPDF (MuPDF) is strict, so the file is made correct here.
        $parts = @(
            "%PDF-1.4",
            "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj",
            "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj",
            "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj",
            "4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj",
            "5 0 obj<</Length 60>>stream",
            "BT /F1 24 Tf 72 760 Td (rusty-printer S03 test page) Tj ET",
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
            $Document, [System.Text.Encoding]::GetEncoding(28591).GetBytes($body))
        Say "a test document was made at $Document ($((Get-Item $Document).Length) bytes)"
    }
    Say "the document to print is $Document ($((Get-Item $Document).Length) bytes)"

    # ---- the print -----------------------------------------------------------
    # Two copies, so the number of pages of the PDF that comes out says whether the copies
    # were honoured.
    Say "the print starts: two copies, one side, in colour, on A4"
    $printOut = & $cli print --printer $Printer --copies 2 --sides simplex --color color --media A4 $Document 2>&1
    Add-Content -Path $report -Value ($printOut | Out-String)
    $printOut | ForEach-Object { Say "  $_" }
    if ($LASTEXITCODE -ne 0) {
        Say "the print failed with the exit code $LASTEXITCODE"
    }

    # The spooler is slow, so the file is waited for.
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

    # ---- the result ----------------------------------------------------------
    $ok = $true
    if (Test-Path $outFile) {
        $bytes = [System.IO.File]::ReadAllBytes($outFile)
        $head = $bytes[0..([Math]::Min(7, $bytes.Length - 1))]
        # The magic is shown in hex and in text. The check is on the text, because the hex has
        # spaces in it and a pattern without spaces never matches.
        $magic = ($head | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
        $magicText = [System.Text.Encoding]::GetEncoding(28591).GetString($head[0..3])
        Say "the PDF that came out: $($bytes.Length) bytes, first bytes: $magic ($magicText)"
        if ($magicText -ne "%PDF") {
            Say "the file does not start with %PDF, so it is not a PDF."
            $ok = $false
        } else {
            Say "the file is a PDF."
        }

        # The number of pages, to see whether the two copies were made. This is an
        # observation, not the pass mark: the copies are put in the DEVMODE of the printer,
        # so it is the driver that decides whether they come out.
        $text = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes)
        $pages = ([regex]::Matches($text, "/Type\s*/Page[^s]")).Count
        Say "the PDF has $pages pages. Two copies of one page would give two."
        if ($pages -lt 2) {
            Say "NOTE: the two copies did not both come out. The driver of the printer may"
            Say "      not take the copies of the DEVMODE. This is not a failure of the backend."
        }
    } else {
        Say "NO PDF came out. The print did not work."
        $ok = $false
    }

    $jobs = @(Get-Printer -Name $Printer -ErrorAction SilentlyContinue | Get-PrintJob -ErrorAction SilentlyContinue)
    Say "there are $($jobs.Count) jobs in the spooler of the printer"

    # ---- the duplex on a printer that really has it --------------------------
    # This part is optional and off by default, because it puts paper on a real printer.
    if ($RealPrinter) {
        Say "the duplex is tried on the real printer: $RealPrinter"
        $realOut = & $cli print --printer $RealPrinter --copies 1 --sides duplexlong --color color --media A4 $Document 2>&1
        Add-Content -Path $report -Value ($realOut | Out-String)
        $realOut | ForEach-Object { Say "  $_" }
        if ($LASTEXITCODE -ne 0) {
            Say "the print on the real printer failed with the exit code $LASTEXITCODE"
        } else {
            Say "the print on the real printer was sent. The paper that comes out of it says"
            Say "whether it is printed on both sides. Look at it and write the answer here:"
            Say "  DUPLEX-RESULT: (filled in by hand)"
        }
    } else {
        Say "the duplex was not tried on a real printer. Give -RealPrinter with the name of a printer to try it."
    }

    Say "the result is: $(if ($ok) { 'PASSED' } else { 'FAILED' })"
} catch {
    Say "the test stopped with an error: $($_.Exception.Message)"
    Say "at: $($_.InvocationInfo.PositionMessage)"
    Say "the result is: FAILED"
    $ok = $false
} finally {
    # The printer of the test and the port are removed, so the machine is left as it was
    # found. The printer of Windows is never touched.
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
