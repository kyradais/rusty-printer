# S02b — the Plan C spike on Windows

This is the **replacement** for the S02 loopback IPP spike. The IPP path is closed: the
*Microsoft IPP Class Driver* needs the IPP port monitor (`ippmon.dll`), an optional Windows
feature, and on the test machine that file was missing. Six runs proved it. This spike tests the
path that does not need any optional feature: a **file drop**.

## What it does

```
any app ──► "rusty-printer Kasir" (Microsoft Print To PDF)
                       │
                       ▼
        C:\ProgramData\RustyPrinter\client\spool\kasir\out.pdf
                       │
              spike_c.exe watches it
                       │
                       ▼
        ...\spool\kasir\job-000001.pdf      (the document, intact)
```

## What you need

- Windows 10 build 19045 or Windows 11
- PowerShell 5.1 (there already)
- Administrator rights (the printer install needs them)
- The **Microsoft Print To PDF** driver. It comes with the *Print-to-PDF* optional feature. If the
  script says it is missing:
  ```
  dism /online /enable-feature /featurename:Printing-PrintToPDFServices-Features
  ```
  or: Settings → Optional features → "Microsoft Print to PDF"

## How to run it

1. Unzip the package anywhere (for example `C:\spike-c`).
2. Open **PowerShell as Administrator**.
3. Run:
   ```powershell
   cd C:\spike-c
   .\run-spike-c.ps1 -ProfileId kasir
   ```
   With two printers on the server:
   ```powershell
   .\run-spike-c.ps1 -ProfileId kasir -SecondProfileId struk
   ```
4. When it is done, send back the folder `C:\spike-c\result` (zip it).

## If PowerShell blocks the script

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
```

## What to look at in the report

| Line | What it means |
|---|---|
| `the driver 'Microsoft Print To PDF' is present: True` | good, go on |
| `the file port was created` | the port exists |
| `the file port does not exist after Add-PrinterPort` | **this is a failure**, report it as is |
| `the port reads back as: Name=... PrinterHostAddress='' PortNumber=''` | normal for a file port |
| `NOTHING ARRIVED in 25 seconds` | **the driver did not write to the file port** — question 1 is "no" |
| `the file is LOCKED, so the spooler is still writing it` | the exclusive open works, the watcher can use it |
| `it IS a PDF` | the driver wrote a PDF, the path works |
| `it is NOT a PDF` | the driver wrote something else — report the bytes |
| `the documents of profile kasir that the watcher took: 2` | **two jobs in a row, both intact** — M1 proven |
| `the port file is still there: True` | the watcher did not take the last document, or the driver wrote after it |

## The questions this answers

1. Does the driver write straight to the file path, without the "Save Print Output As" dialog?
2. Which pickup pattern works: rename, exclusive open, or neither?
3. Do two jobs in a row arrive intact and separated? (M1)
4. Can the DEVMODE be read and written, and does it survive a reboot? (M8, M5)
5. Does the PDF carry the paper, the orientation and the colour the user chose? (M4)
6. What is different on Windows 11? (M6)
7. Can two profiles live on one client at the same time, each with its own file port? (M10)

## Cleaning up

```powershell
.\cleanup-printers.ps1 -All
```

The printers and the file ports are removed. The spool folder stays, with the documents in it.
