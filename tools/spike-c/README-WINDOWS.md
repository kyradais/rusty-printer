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
2. Open **Command Prompt as Administrator** (right click, "Run as administrator").
3. Run:
   ```
   cd \d C:\spike-c
   run-spike-c.cmd
   ```
   With two printers on the server:
   ```
   run-spike-c.cmd kasir struk
   ```
4. When it is done, send back the folder `C:\spike-c\result` (zip it).

### The mode that matters: print by hand

```
run-spike-c.cmd manual
```

The script does not print anything itself in this mode. It only watches, and it says so on the
screen. **You** open a document in Word or in the browser, press print, choose
`rusty-printer kasir` and press print. The script waits 120 seconds for the document and writes
down what arrived.

This is the path the product has to support, so it is the one that matters. Use this mode when the
automatic one does not get a document.

```
run-spike-c.cmd kasir struk manual
```

for two printers, printed by hand.

**Use the .cmd file, not the .ps1.** The .cmd does not depend on the execution policy and it
checks that the shell is an administrator one before it starts.

The .ps1 can be run directly too, if the shell is already an administrator one:
```powershell
cd C:\spike-c
.\run-spike-c.ps1 -ProfileId kasir
```

**If the result folder is empty:** the report is written as the run goes on, so an empty folder
means the script died before its first line. Run the .ps1 directly and read the error on the
screen. If it still fails, send the text of the error.

## What to look at in the report

| Line | What it means |
|---|---|
| `the driver 'Microsoft Print To PDF' is present: True` | good, go on |
| `the DEVMODE was written with DocumentProperties: paper=A4 ... copies=1` | the settings of the printer can be set (question 4) |
| `the DEVMODE reads back: paper='A4' (number 9) ... copies=1` | they can be read back too |
| `the DEVMODE could not be written with DocumentProperties: ...` | the settings stay at the defaults. Say so, the paper and the colour are then wrong |
| `ACCEPTED. it reads back as: ...` | one form of a file port was accepted. **Which one?** A = the full file path, B = the folder, C = PORTPROMPT |
| `REFUSED: ...` | that form was refused, the next one was tried |
| `no form of a file port was accepted` | **a failure**, report the whole block as it is |
| `the port reads back as: Name=... host='' number=''` | normal for a file port |
| `NOTHING ARRIVED in 25 seconds` | **the driver did not write to the file port** — question 1 is "no" |
| `the file is LOCKED, so the spooler is still writing it` | the exclusive open works, the watcher can use it |
| `the watcher already moved the document out of the port` | it arrived, the watcher was faster than the script |
| `it IS a PDF` | the driver wrote a PDF, the path works |
| `it is NOT a PDF` | the driver wrote something else — report the bytes |
| `A DOCUMENT ARRIVED: job-000002.pdf  5818 bytes` | a print by hand arrived |
| `the documents of profile kasir that the watcher took: 2` | **two jobs in a row, both intact** — M1 proven |
| `the documents of profile kasir that the watcher took: 1` | only one job arrived. If the second print was made by hand right after the first, the file port was overwritten before the watcher took it. That is the race of BLUEPRINT §5.5 |
| `the port file is still there: True` | the watcher did not take the last document, or the driver wrote after it |
| `and there ARE windows waiting on the screen: ...` | the driver is asking the user where to save (the PORTPROMPT case) |
| `the settings could not be written: ...` | the printer works but its paper and colour are the defaults |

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
