# What the machine knows about its printers.
#
# The list of the printers came back with no papers and no duplex for every printer of the
# machine, even for the EPSON printers that really have a duplex. So the reading of the
# DEVMODE is not working, and the reason is not known.
#
# This script does not guess. It writes down everything that the machine can say about one
# printer, from every place that can say it, so the next run tells what is really there.

param(
    # The printer to look at. When it is empty the first printer that has a duplex is
    # looked at, and if there is none, the first printer at all.
    [string]$Printer = "",
    # The folder the result is written to.
    [string]$ResultFolder = "C:\rusty-s03\result"
)

$ErrorActionPreference = "Continue"
New-Item -ItemType Directory -Force -Path $ResultFolder | Out-Null
$out = Join-Path $ResultFolder "printer-info.txt"

function Say($text) {
    Write-Output $text
    Add-Content -Path $out -Value $text
}

Say "what the machine knows about its printers"
Say "generated at $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"

# ---- which printer --------------------------------------------------------
$all = @(Get-Printer -ErrorAction SilentlyContinue)
Say ""
Say "there are $($all.Count) printers"

if (-not $Printer) {
    # Prefer a printer that really has a duplex, so the answer is worth something.
    $candidate = @(Get-CimInstance Win32_Printer -ErrorAction SilentlyContinue | Where-Object { $_.Duplex })[0]
    if ($candidate) {
        $Printer = $candidate.Name
        Say "a printer with a duplex was picked: $Printer"
    } elseif ($all.Count -gt 0) {
        $Printer = $all[0].Name
        Say "the first printer was picked: $Printer"
    }
}
if (-not $Printer) {
    Say "there is no printer on this machine."
    exit 1
}
Say "the printer that is looked at: $Printer"

# ---- what Get-Printer says ------------------------------------------------
Say ""
Say "=== Get-Printer ==="
try {
    $p = Get-Printer -Name $Printer -ErrorAction Stop
    Say "Name        : $($p.Name)"
    Say "DriverName  : $($p.DriverName)"
    Say "PortName    : $($p.PortName)"
    Say "PrinterStatus: $($p.PrinterStatus)"
    Say "WorkOffline : $($p.WorkOffline)"
    Say "Type        : $($p.Type)"
    Say "Shared      : $($p.Shared)"
    Say "all the properties: $((($p.PSObject.Properties | ForEach-Object { $_.Name }) -join ', '))"
} catch {
    Say "Get-Printer failed: $($_.Exception.Message)"
}

# ---- what Get-PrintConfiguration says ------------------------------------
Say ""
Say "=== Get-PrintConfiguration ==="
try {
    $c = Get-PrintConfiguration -PrinterName $Printer -ErrorAction Stop
    Say "all the properties: $((($c.PSObject.Properties | ForEach-Object { $_.Name }) -join ', '))"
    foreach ($prop in $c.PSObject.Properties) {
        Say ("  {0} = {1}" -f $prop.Name, $prop.Value)
    }
} catch {
    Say "Get-PrintConfiguration failed: $($_.Exception.Message)"
}

# ---- what the print management service says ------------------------------
Say ""
Say "=== Get-PrintConfiguration -Full (the service, not the printer) ==="
try {
    $cf = Get-PrintConfiguration -PrinterName $Printer -Full -ErrorAction Stop
    foreach ($prop in $cf.PSObject.Properties) {
        Say ("  {0} = {1}" -f $prop.Name, ($prop.Value | Out-String).Trim())
    }
} catch {
    Say "Get-PrintConfiguration -Full failed: $($_.Exception.Message)"
}

# ---- what WMI says -------------------------------------------------------
Say ""
Say "=== Win32_Printer ==="
try {
    $w = @(Get-CimInstance Win32_Printer -ErrorAction Stop)
    Say "there are $($w.Count) printers in WMI"
    foreach ($one in $w) {
        Say ("  {0}" -f $one.Name)
        Say ("    Duplex       = {0}" -f $one.Duplex)
        Say ("    PaperSizes   = {0}" -f (($one.PaperSizes) -join ', '))
        Say ("    PaperSizeSupported = {0}" -f (($one.PaperSizeSupported) -join ', '))
        Say ("    WorkOffline  = {0}" -f $one.WorkOffline)
        Say ("    PrinterStatus = {0}" -f $one.PrinterStatus)
        Say ("    DefaultPaperType = {0}" -f $one.DefaultPaperType)
        Say ("    DriverName   = {0}" -f $one.DriverName)
    }
} catch {
    Say "Get-CimInstance Win32_Printer failed: $($_.Exception.Message)"
}

# ---- what the raw DEVMODE says -------------------------------------------
# The DEVMODE of the printer is asked for with the call of the print system. This is the
# place where the papers and the duplex really live, and it is the same place that the
# client service uses to lock the settings of the printer it installs.
Say ""
Say "=== the raw DEVMODE ==="
try {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class DevMode {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public short dmSpecVersion; public short dmDriverVersion; public short dmSize;
        public short dmDriverExtra; public int dmFields;
        public short dmOrientation; public short dmPaperSize; public short dmPaperLength;
        public short dmPaperWidth; public short dmScale; public short dmCopies;
        public short dmDefaultSource; public short dmPrintQuality;
        public short dmColor; public short dmDuplex; public short dmYResolution;
        public short dmTTOption; public short dmCollate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public short dmLogPixels; public int dmBitsPerPel; public int dmPelsWidth;
        public int dmPelsHeight; public int dmDisplayFlags; public int dmDisplayFrequency;
        public int dmICMMethod; public int dmICMIntent; public int dmMediaType;
        public int dmDitherType; public int dmReserved1; public int dmReserved2;
        public int dmPanningWidth; public int dmPanningHeight;
    }
    [DllImport("winspool.drv", EntryPoint = "DocumentPropertiesW", SetLastError = true)]
    public static extern int DocumentProperties(IntPtr hwnd, IntPtr hPrinter, string name, ref DEVMODE dm, IntPtr mode);
    [DllImport("winspool.drv", SetLastError = true)]
    public static extern bool OpenPrinter(string name, out IntPtr handle, IntPtr defaults);
    [DllImport("winspool.drv", SetLastError = true)]
    public static extern bool ClosePrinter(IntPtr handle);
    [DllImport("winspool.drv", EntryPoint = "DeviceCapabilitiesW", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern int DeviceCapabilities(string device, string port, short capability, IntPtr output, IntPtr input);
}
'@ -ErrorAction Stop

    $handle = [IntPtr]::Zero
    if ([DevMode]::OpenPrinter($Printer, [ref]$handle, [IntPtr]::Zero)) {
        Say "the printer was opened"
        $dm = New-Object DevMode+DEVMODE
        $size = [DevMode]::DocumentProperties([IntPtr]::Zero, $handle, $Printer, [ref]$dm, 0)
        Say "the size of the DEVMODE is $size"
        if ($size -gt 0) {
            $dm2 = New-Object DevMode+DEVMODE
            $dm2.dmSize = [int16]$size
            $got = [DevMode]::DocumentProperties([IntPtr]::Zero, $handle, $Printer, [ref]$dm2, 2)
            Say "the read returned $got"
            Say ("dmDeviceName     = {0}" -f $dm2.dmDeviceName)
            Say ("dmSize           = {0}" -f $dm2.dmSize)
            Say ("dmFields         = 0x{0:X}" -f $dm2.dmFields)
            Say ("dmOrientation    = {0}" -f $dm2.dmOrientation)
            Say ("dmPaperSize      = {0}" -f $dm2.dmPaperSize)
            Say ("dmPaperLength    = {0}" -f $dm2.dmPaperLength)
            Say ("dmPaperWidth     = {0}" -f $dm2.dmPaperWidth)
            Say ("dmScale          = {0}" -f $dm2.dmScale)
            Say ("dmCopies         = {0}" -f $dm2.dmCopies)
            Say ("dmDefaultSource  = {0}" -f $dm2.dmDefaultSource)
            Say ("dmPrintQuality   = {0}" -f $dm2.dmPrintQuality)
            Say ("dmColor          = {0}" -f $dm2.dmColor)
            Say ("dmDuplex         = {0}" -f $dm2.dmDuplex)
            Say ("dmCollate        = {0}" -f $dm2.dmCollate)
            Say ("dmFormName       = {0}" -f $dm2.dmFormName)
        }
        [void][DevMode]::ClosePrinter($handle)
    } else {
        Say "the printer could not be opened: the error is $([System.Runtime.InteropServices.Marshal]::GetLastWin32Error())"
    }
} catch {
    Say "the raw DEVMODE could not be read: $($_.Exception.Message)"
}

# ---- what the printer says it can do ---------------------------------------
# DeviceCapabilities is the call that says what the printer can do. DC_PAPERS gives the
# DMPAPER_* numbers the printer has, and DC_DUPLEX gives the number of the ways of
# printing, where more than one way means it can print on both sides.
Say ""
Say "=== DeviceCapabilities ==="
# Every printer is measured, and not only the one that was picked. The duplex of the real
# printers of the machine was never measured before, because only one printer was looked at,
# and that one is the Microsoft Print To PDF, which cannot print on both sides.
$toMeasure = @()
if ($Printer) { $toMeasure += $Printer }
foreach ($one in $all) { if ($toMeasure -notcontains $one.Name) { $toMeasure += $one.Name } }

foreach ($name in $toMeasure) {
    $handle = [IntPtr]::Zero
    if ([DevMode]::OpenPrinter($name, [ref]$handle, [IntPtr]::Zero)) {
        try {
            $count = [DevMode]::DeviceCapabilities($name, $null, 2, [IntPtr]::Zero, [IntPtr]::Zero)
            if ($count -gt 0) {
                $buf = [Runtime.InteropServices.Marshal]::AllocHGlobal($count * 2)
                try {
                    $got = [DevMode]::DeviceCapabilities($name, $null, 2, $buf, [IntPtr]::Zero)
                    $list = @()
                    for ($i = 0; $i -lt $got; $i++) {
                        $list += [Runtime.InteropServices.Marshal]::ReadInt16($buf, $i * 2)
                    }
                    Say ("  '{0}': papers {1}" -f $name, ($list -join ', '))
                } finally {
                    [Runtime.InteropServices.Marshal]::FreeHGlobal($buf)
                }
            } else {
                Say ("  '{0}': no papers" -f $name)
            }
            # The names of the papers and their sizes. SumatraPDF needs the three counts to
            # be the same, or it gives up on the printer and prints nothing.
            $nameCount = [DevMode]::DeviceCapabilities($name, $null, 16, [IntPtr]::Zero, [IntPtr]::Zero)
            $sizeCount = [DevMode]::DeviceCapabilities($name, $null, 3, [IntPtr]::Zero, [IntPtr]::Zero)
            Say ("  '{0}': DC_PAPERNAMES is {1}, DC_PAPERSIZE is {2}, the counts agree: {3}" -f `
                $name, $nameCount, $sizeCount, ($count -eq $nameCount -and $count -eq $sizeCount))

            # The names of the papers, as the driver writes them.
            if ($nameCount -gt 0) {
                $buf = [Runtime.InteropServices.Marshal]::AllocHGlobal($nameCount * 64 * 2)
                try {
                    $got = [DevMode]::DeviceCapabilities($name, $null, 16, $buf, [IntPtr]::Zero)
                    $list = @()
                    for ($i = 0; $i -lt $got; $i++) {
                        $at = $i * 64 * 2
                        $list += [Runtime.InteropServices.Marshal]::PtrToStringUni([IntPtr]::Add($buf, $at)).Trim()
                    }
                    Say ("  '{0}': the names are {1}" -f $name, ($list -join ' | '))
                } finally {
                    [Runtime.InteropServices.Marshal]::FreeHGlobal($buf)
                }
            }

            # The size of every paper. DC_PAPERSIZE gives an array of POINT, and a POINT is
            # two LONG, so every paper takes eight bytes and not four. A buffer of four bytes
            # per paper is too small, the print system writes eight bytes into it, and the
            # process dies without a word.
            if ($sizeCount -gt 0 -and $sizeCount -eq $count) {
                $buf = [Runtime.InteropServices.Marshal]::AllocHGlobal($sizeCount * 8)
                try {
                    $got = [DevMode]::DeviceCapabilities($name, $null, 3, $buf, [IntPtr]::Zero)
                    $list = @()
                    for ($i = 0; $i -lt $got; $i++) {
                        $at = $i * 8
                        $w = [Runtime.InteropServices.Marshal]::ReadInt32($buf, $at)
                        $h = [Runtime.InteropServices.Marshal]::ReadInt32($buf, $at + 4)
                        $list += ("{0}x{1}" -f $w, $h)
                    }
                    Say ("  '{0}': the sizes are {1}" -f $name, ($list -join ' | '))
                } finally {
                    [Runtime.InteropServices.Marshal]::FreeHGlobal($buf)
                }
            }

            # DC_DUPLEX is 7. The number 6 is DC_BINS, the number of the paper trays.
            $duplexWays = [DevMode]::DeviceCapabilities($name, $null, 7, [IntPtr]::Zero, [IntPtr]::Zero)
            Say ("  '{0}': DC_DUPLEX is {1}" -f $name, $duplexWays)
        } finally {
            [void][DevMode]::ClosePrinter($handle)
        }
    } else {
        Say ("  '{0}' could not be opened: the error is {1}" -f $name, [System.Runtime.InteropServices.Marshal]::GetLastWin32Error())
    }
}

# ---- what SumatraPDF says about the printers -----------------------------
Say ""
Say "=== SumatraPDF -list-printers ==="
$sumatra = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "SumatraPDF.exe"
if (Test-Path $sumatra) {
    try {
        $out2 = & $sumatra -list-printers 2>&1
        $out2 | ForEach-Object { Say "  $_" }
    } catch {
        Say "SumatraPDF -list-printers failed: $($_.Exception.Message)"
    }
} else {
    Say "SumatraPDF.exe is not next to this script"
}

Say ""
Say "the end of the report"
