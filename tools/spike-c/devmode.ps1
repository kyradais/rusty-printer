<#
.SYNOPSIS
    Reads and writes the DEVMODE of a Windows printer.

.DESCRIPTION
    The DEVMODE is the set of settings a printer has: paper, orientation, copies, colour,
    duplex. It is what the Windows print dialog shows, and it is what decides how the
    driver renders the document.

    Two ways to touch it exist in the world:

      - Set-PrintConfiguration, which is the modern one, but it is not everywhere.
      - The DocumentProperties call of winspool.drv, which is the old one and is
        everywhere. This script uses the old one, so the result does not depend on the
        version of PowerShell.

    This answers question 4 of S02b: can the DEVMODE be read and written?

.EXAMPLE
    . .\devmode.ps1
    Get-PrinterDevMode -PrinterName "rusty-printer kasir"
    Set-PrinterDevMode -PrinterName "rusty-printer kasir" -PaperSize A4 -Orientation portrait -ColorMode color -Copies 1
#>

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class DevModeApi
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct DEVMODE
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public ushort dmSpecVersion;
        public ushort dmDriverVersion;
        public ushort dmSize;
        public ushort dmDriverExtra;
        public uint   dmFields;
        public short  dmOrientation;
        public short  dmPaperSize;
        public short  dmPaperLength;
        public short  dmPaperWidth;
        public short  dmScale;
        public short  dmCopies;
        public short  dmDefaultSource;
        public short  dmPrintQuality;
        public short  dmColor;
        public short  dmDuplex;
        public short  dmYResolution;
        public short  dmTTOption;
        public short  dmCollate;
        // the padding that the 32 bit members need, so the offsets stay right
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public ushort dmLogPixels;
        public uint   dmBitsPerPel;
        public uint   dmPelsWidth;
        public uint   dmPelsHeight;
        public uint   dmDisplayFlags;
        public uint   dmDisplayFrequency;
        public uint   dmICMMethod;
        public uint   dmICMIntent;
        public uint   dmMediaType;
        public uint   dmDitherType;
        public uint   dmReserved1;
        public uint   dmReserved2;
        public uint   dmPanningWidth;
        public uint   dmPanningHeight;
    }

    [DllImport("winspool.drv", EntryPoint = "DocumentProperties", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern int DocumentProperties(IntPtr hwnd, IntPtr hPrinter, string device,
        IntPtr devModeIn, IntPtr devModeOut, int mode);

    // The handle is an OUT parameter. Leaving it as a plain IntPtr is what made
    // OpenPrinter fail with the error 87 (ERROR_INVALID_PARAMETER): the handle was never
    // written back, so the call got an invalid parameter.
    [DllImport("winspool.drv", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool OpenPrinter(string name, out IntPtr handle, IntPtr defaultDev, ref uint session);

    [DllImport("winspool.drv", SetLastError = true)]
    public static extern bool ClosePrinter(IntPtr hPrinter);

    public const int DM_IN_BUFFER  = 1;
    public const int DM_OUT_BUFFER = 2;
}
"@ -ErrorAction SilentlyContinue

# The paper sizes, by the number Windows uses.
$script:PaperSizes = @{
    "Letter" = 1
    "Legal"  = 5
    "A4"     = 9
    "A5"     = 11
}
$script:PaperNames = @{
    1 = "Letter"; 5 = "Legal"; 9 = "A4"; 11 = "A5"
}

function Get-PrinterDevMode {
    <#
    .SYNOPSIS
        Reads the DEVMODE of a printer.
    #>
    param([Parameter(Mandatory = $true)][string]$PrinterName)

    $session = 0
    $handle = [IntPtr]::Zero
    if (-not [DevModeApi]::OpenPrinter($PrinterName, [ref]$handle, [IntPtr]::Zero, [ref]$session)) {
        throw "the printer '$PrinterName' could not be opened: $([System.Runtime.InteropServices.Marshal]::GetLastWin32Error())"
    }
    try {
        # The first call says how many bytes the DEVMODE of this driver has. The mode here
        # has to be 0, that is the size query. With DM_OUT_BUFFER and no buffer the call
        # gives nothing, and the buffer stays empty, so the read shows all zeroes.
        $size = [DevModeApi]::DocumentProperties([IntPtr]::Zero, $handle, $PrinterName,
                                                [IntPtr]::Zero, [IntPtr]::Zero, 0)
        if ($size -le 0) {
            throw "the driver of '$PrinterName' gave no DEVMODE, the size is $size"
        }
        $buf = [System.Runtime.InteropServices.Marshal]::AllocHGlobal($size)
        try {
            $r = [DevModeApi]::DocumentProperties([IntPtr]::Zero, $handle, $PrinterName,
                                            [IntPtr]::Zero, $buf,
                                            [DevModeApi]::DM_OUT_BUFFER)
            if ($r -lt 0) {
                throw "the DEVMODE of '$PrinterName' could not be read, the call gave $r"
            }
            $dm = [System.Runtime.InteropServices.Marshal]::PtrToStructure($buf, [type][DevModeApi+DEVMODE])
            return [pscustomobject]@{
                DeviceName    = $dm.dmDeviceName
                PaperSize     = $dm.dmPaperSize
                PaperName     = $(if ($script:PaperNames.ContainsKey([int]$dm.dmPaperSize)) { $script:PaperNames[[int]$dm.dmPaperSize] } else { "number $($dm.dmPaperSize)" })
                FormName      = $dm.dmFormName
                Orientation   = $dm.dmOrientation   # 1 = portrait, 2 = landscape
                Copies        = $dm.dmCopies
                Color         = $dm.dmColor        # 1 = monochrome, 2 = colour
                Duplex        = $dm.dmDuplex       # 1 = simplex, 2 = long edge, 3 = short edge
                Scale         = $dm.dmScale
                Fields        = $dm.dmFields
                Raw           = $dm
                Buffer        = $buf
                BufferSize    = $size
            }
        } finally {
            [System.Runtime.InteropServices.Marshal]::FreeHGlobal($buf)
        }
    } finally {
        [DevModeApi]::ClosePrinter($handle) | Out-Null
    }
}

function Test-PrinterDevMode {
    <#
    .SYNOPSIS
        Says whether a printer has real settings, or only zeroes.

    .DESCRIPTION
        A printer that was never set can hand back a DEVMODE that is all zeroes. A write
        that quietly leaves zeroes behind is not a write at all, so the caller has to know.
    #>
    param([Parameter(Mandatory = $true)][string]$PrinterName)

    try {
        $dm = Get-PrinterDevMode -PrinterName $PrinterName
    } catch {
        return [pscustomobject]@{ Usable = $false; Reason = "the DEVMODE could not be read: $($_.Exception.Message)" }
    }

    if ($dm.Fields -eq 0 -and $dm.Copies -eq 0 -and $dm.Orientation -eq 0 -and $dm.PaperSize -eq 0) {
        return [pscustomobject]@{ Usable = $false; Reason = "the DEVMODE is all zeroes, the driver gave nothing" }
    }
    return [pscustomobject]@{ Usable = $true; Reason = "" }
}

function Set-PrinterDevMode {
    <#
    .SYNOPSIS
        Writes the DEVMODE of a printer.
    .DESCRIPTION
        Only the settings that are asked for are changed. The rest of the DEVMODE keeps
        what the driver had, so nothing is lost.
    #>
    param(
        [Parameter(Mandatory = $true)][string]$PrinterName,
        [string]$PaperSize = "",
        [ValidateSet("portrait", "landscape")][string]$Orientation = "",
        [ValidateSet("color", "monochrome")][string]$ColorMode = "",
        [int]$Copies = 0,
        [ValidateSet("simplex", "duplex", "duplexshort")][string]$Duplex = ""
    )

    $session = 0
    $handle = [IntPtr]::Zero
    if (-not [DevModeApi]::OpenPrinter($PrinterName, [ref]$handle, [IntPtr]::Zero, [ref]$session)) {
        throw "the printer '$PrinterName' could not be opened: $([System.Runtime.InteropServices.Marshal]::GetLastWin32Error())"
    }
    try {
        $size = [DevModeApi]::DocumentProperties([IntPtr]::Zero, $handle, $PrinterName,
                                                [IntPtr]::Zero, [IntPtr]::Zero, 0)
        if ($size -le 0) { throw "the driver of '$PrinterName' gave no DEVMODE" }

        $buf = [System.Runtime.InteropServices.Marshal]::AllocHGlobal($size)
        try {
            $r = [DevModeApi]::DocumentProperties([IntPtr]::Zero, $handle, $PrinterName,
                                            [IntPtr]::Zero, $buf,
                                            [DevModeApi]::DM_OUT_BUFFER)
            if ($r -lt 0) { throw "the DEVMODE of '$PrinterName' could not be read, the call gave $r" }
            $dm = [System.Runtime.InteropServices.Marshal]::PtrToStructure($buf, [type][DevModeApi+DEVMODE])

            # DM_ORIENTATION 0x1, DM_PAPERSIZE 0x2, DM_COPIES 0x100, DM_COLOR 0x800, DM_DUPLEX 0x1000
            $fields = $dm.dmFields

            if ($PaperSize) {
                $n = $script:PaperSizes[$PaperSize]
                $dm.dmPaperSize = [int16]$n
                $dm.dmFields = $fields -bor 0x2
                $fields = $dm.dmFields
            }
            if ($Orientation) {
                $dm.dmOrientation = [int16]$(if ($Orientation -eq "landscape") { 2 } else { 1 })
                $dm.dmFields = $fields -bor 0x1
                $fields = $dm.dmFields
            }
            if ($Copies -gt 0) {
                $dm.dmCopies = [int16]$Copies
                $dm.dmFields = $fields -bor 0x100
                $fields = $dm.dmFields
            }
            if ($ColorMode) {
                $dm.dmColor = [int16]$(if ($ColorMode -eq "monochrome") { 1 } else { 2 })
                $dm.dmFields = $fields -bor 0x800
                $fields = $dm.dmFields
            }
            if ($Duplex) {
                $dm.dmDuplex = [int16]$(switch ($Duplex) { "duplex" { 2 } "duplexshort" { 3 } default { 1 } })
                $dm.dmFields = $fields -bor 0x1000
                $fields = $dm.dmFields
            }

            $ptr = [System.Runtime.InteropServices.Marshal]::AllocHGlobal($size)
            try {
                [System.Runtime.InteropServices.Marshal]::StructureToPtr($dm, $ptr, $false)
                $r = [DevModeApi]::DocumentProperties([IntPtr]::Zero, $handle, $PrinterName,
                                                     $ptr, [IntPtr]::Zero,
                                                     [DevModeApi]::DM_IN_BUFFER)
                if ($r -eq 0) {
                    throw "the DEVMODE of '$PrinterName' was refused: $([System.Runtime.InteropServices.Marshal]::GetLastWin32Error())"
                }
            } finally {
                [System.Runtime.InteropServices.Marshal]::FreeHGlobal($ptr)
            }

            # The write has to be checked, not assumed. A write that leaves zeroes behind
            # is worse than no write at all, because it wipes the settings the driver had.
            $check = Test-PrinterDevMode -PrinterName $PrinterName
            if (-not $check.Usable) {
                throw "the write was accepted, but the DEVMODE reads back empty: $($check.Reason)"
            }
            $back = Get-PrinterDevMode -PrinterName $PrinterName
            if ($PaperSize -and $back.PaperSize -ne $script:PaperSizes[$PaperSize]) {
                throw "the write was accepted, but the paper reads back as '$($back.PaperName)' and not '$PaperSize'"
            }
        } finally {
            [System.Runtime.InteropServices.Marshal]::FreeHGlobal($buf)
        }
    } finally {
        [DevModeApi]::ClosePrinter($handle) | Out-Null
    }
}
