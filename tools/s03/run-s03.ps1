# The manual test of the print backend (S03)
#
# It runs the real backend on a real Windows machine: it lists the printers, prints a PDF
# through SumatraPDF, and checks that the PDF came out.
#
# The printer "Microsoft Print to PDF" of Windows 10 and 11 asks for the name of the file
# every time, so the printer is put on a file port for the length of the test and put back
# afterwards. That is the same way the Plan C spike worked (docs/SPIKE-C-RESULTS.md).
#
# Everything is written to the result folder as the run goes on, so a crash still leaves
# something behind.

param(
    # The folder the result is written to.
    [string]$ResultFolder = "C:\rusty-s03\result",
    # Where SumatraPDF.exe is. When it is empty the script looks for it next to the exe and
    # then on the PATH.
    [string]$Sumatra = "",
    # The printer to print to. When it is empty the Microsoft Print to PDF printer is used.
    [string]$Printer = "",
    # The file to print. When it is empty a small PDF is made.
    [string]$Document = ""
)

$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$report = Join-Path $ResultFolder "report.txt"

function Say($text) {
    $line = "[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text
    Write-Output $line
    Add-Content -Path $report -Value $line
}

Say "the manual test of the print backend starts"

$portName = ""
$printerWasChanged = $false
$originalPort = ""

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
    if (-not $Sumatra) {
        $next = Join-Path $scriptFolder "SumatraPDF.exe"
        if (Test-Path $next) { $Sumatra = $next }
    }
    if ($Sumatra -and (Test-Path $Sumatra)) {
        Say "SumatraPDF is at $Sumatra"
        $env:RUSTY_SUMATRA = $Sumatra
    } else {
        Say "SumatraPDF was not found. Put SumatraPDF.exe next to rusty-cli.exe, or give the path with -Sumatra."
    }

    # ---- the printers --------------------------------------------------------
    Say "the printers of the machine:"
    $printersRaw = & $cli printers --json 2>&1
    Add-Content -Path $report -Value ($printersRaw | Out-String)
    $printersRaw | ForEach-Object { Say "  $_" }

    $names = @()
    try {
        $parsed = $printersRaw | ConvertFrom-Json
        if ($parsed.printers) { $names = @($parsed.printers | ForEach-Object { $_.name }) }
    } catch {
        Say "the list of the printers could not be read: $($_.Exception.Message)"
    }
    Say "the printers are: $($names -join ', ')"

    if (-not $Printer) {
        $Printer = $names | Where-Object { $_ -like "*Print to PDF*" } | Select-Object -First 1
    }
    if (-not $Printer) {
        Say "no printer to print to was chosen. Give one with -Printer."
        exit 1
    }
    Say "the printer to print to is: $Printer"

    # ---- the printer on a file port -----------------------------------------
    # The printer is put on a file port, so the PDF lands in a file with a name that is known,
    # and the spooler does not ask anything.
    $printFolder = Join-Path $ResultFolder "printed"
    New-Item -ItemType Directory -Force -Path $printFolder | Out-Null
    $outFile = Join-Path $printFolder "printed.pdf"
    if (Test-Path $outFile) { Remove-Item $outFile -Force }

    $printerObject = Get-Printer -Name $Printer -ErrorAction SilentlyContinue
    if ($printerObject) {
        $originalPort = $printerObject.PortName
        Say "the printer is on the port: $originalPort"

        # The port of the printer has to be a path that exists, so the folder is made first.
        $portName = $outFile
        if (Get-PrinterPort -Name $portName -ErrorAction SilentlyContinue) {
            Say "the port $portName is already there"
        } else {
            try {
                Add-PrinterPort -Name $portName -ErrorAction Stop
                Say "the port was made: $portName"
            } catch {
                Say "the port could not be made: $($_.Exception.Message)"
            }
        }
        try {
            Set-Printer -Name $Printer -PortName $portName -ErrorAction Stop
            $printerWasChanged = $true
            Say "the printer was put on the file port"
        } catch {
            Say "the printer could not be put on the file port: $($_.Exception.Message)"
            Say "the print will ask for the name of the file, so it has to be confirmed by hand"
        }
    }

    # ---- the document --------------------------------------------------------
    if (-not $Document) {
        $Document = Join-Path $ResultFolder "test.pdf"
        # A small PDF with one page of A4, made here so the test needs nothing else.
        $content = @"
%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>endobj
4 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
5 0 obj<</Length 60>>stream
BT /F1 24 Tf 72 760 Td (rusty-printer S03 test page) Tj ET
endstream
endobj
trailer<</Root 1 0 R>>
"@
        Set-Content -Path $Document -Value $content -Encoding ASCII
        Say "a test document was made at $Document"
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
        $magic = ($head | ForEach-Object { '{0:X2}' -f $_ }) -join ' '
        Say "the PDF that came out: $($bytes.Length) bytes, first bytes: $magic"
        if ($magic -notlike "252D504446*") {
            Say "the file does not start with %PDF, so it is not a PDF."
            $ok = $false
        }

        # The number of pages, to see whether the two copies were made.
        $text = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes)
        $pages = ([regex]::Matches($text, "/Type\s*/Page[^s]")).Count
        Say "the PDF has $pages pages. Two copies of one page should give two."
        if ($pages -lt 2) {
            Say "the two copies did not both come out."
            $ok = $false
        }
    } else {
        Say "NO PDF came out. The print did not work."
        $ok = $false
    }

    $jobs = @(Get-Printer -Name $Printer -ErrorAction SilentlyContinue | Get-PrintJob -ErrorAction SilentlyContinue)
    Say "there are $($jobs.Count) jobs in the spooler of the printer"

    Say "the result is: $(if ($ok) { 'PASSED' } else { 'FAILED' })"
} catch {
    Say "the test stopped with an error: $($_.Exception.Message)"
    Say "at: $($_.InvocationInfo.PositionMessage)"
    Say "the result is: FAILED"
    $ok = $false
} finally {
    # The printer is put back the way it was, so the machine is left as it was found.
    if ($printerWasChanged -and $originalPort) {
        try {
            Set-Printer -Name $Printer -PortName $originalPort -ErrorAction Stop
            Say "the printer was put back on the port $originalPort"
        } catch {
            Say "the printer could not be put back on the port $originalPort: $($_.Exception.Message)"
        }
    }
}

if (-not $ok) { exit 1 }
exit 0
