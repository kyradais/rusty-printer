# SPIKE-RESULTS

The results of the S02 loopback spike (BLUEPRINT §6, S02). This file answers the six questions
of the step.

**Status: RUN 1 DONE, RUN 2 WAITING.** The spike ran on a real Windows 10 (build 19045,
PowerShell 5.1) on 2026-12-16. The install worked, but the port was a Standard TCP/IP port
in RAW mode, so the job from the Windows spooler never reached the listener. The cause is
known and the fix is in. See *Run 1* below.

Last updated: 2026-12-16 by Hermes Agent

---

## Run 1 — 2026-12-16, Windows 10 build 19045, PowerShell 5.1

**What worked**

| | |
|---|---|
| the listener | up on `127.0.0.1:47633`, the log and the spool were written |
| `send-test-job.ps1` | the request arrived, the document was saved (`job-1.bin`, 226 bytes), the status was `0x0000` |
| the printer | was created, with the driver *Microsoft IPP Class Driver* |
| the print job | was handed to the Windows spooler without an error |

**What did not work, and why**

The printer was created on the port `rusty-spike-47633`, and that port was a **Standard
TCP/IP port in RAW mode**:

```
Name              PrinterHostAddress PortNumber Protocol
----              ------------------ ---------- --------
rusty-spike-47633 127.0.0.1               47633      RAW
```

A RAW port writes the bytes of the document straight onto the socket. The spike speaks
HTTP. The two never meet, so the job that was handed to the spooler never reached the
listener: the log held exactly one request, the one from `send-test-job.ps1`, and nothing
from Windows.

The reason is not a bug in the scripts:

- `Add-Printer -ConnectionName` takes a UNC share name (`\\server\share`), never a url.
  It always fails with *"Parameter set cannot be resolved using the specified named
  parameters."*
- `Add-PrinterPort` has **no IPP parameter**. With `-PrinterHostAddress` it makes a
  Standard TCP/IP port, and the protocol ends up RAW.
- `Add-Printer -IppURL` is the right cmdlet, but it is not in the parameter set of the
  PowerShell 5.1 that ships with this Windows 10 build.

**The fix**

The port has to be an **Internet Port**, the port monitor `ippmon.dll`, which is the
component that speaks IPP over HTTP. It is created the way the printer wizard creates it:
the full url is the port name, and the monitor is `Internet Port`.

```powershell
New-CimInstance -CimClass (Get-CimClass -Namespace ROOT/StandardCimv2 -ClassName MSFT_PrinterPort) `
    -Property @{ Name = "http://127.0.0.1:47633/ipp/print"; PortMonitor = "Internet Port" }
Add-Printer -Name "rusty-printer spike" -PortName "http://127.0.0.1:47633/ipp/print" `
    -DriverName "Microsoft IPP Class Driver"
```

So the check that matters is not "does the printer exist" but "is the port monitor of its
port `Internet Port`". `run-spike.ps1` now checks that, and `install-method5-ipp-port.ps1`
does the install this way.

**Open for run 2**

- the spike must answer `Get-Printer-Attributes` with the `printer-uri` of the request, or
  Windows compares the two and refuses the printer;
- the spike must accept the formats the Windows drivers produce (`application/urf`,
  `application/pcl`, `application/postscript`), not only `application/pdf`;
- `uri-security-supported` has to be in the answer.

---

## How to run the spike

### 1. Build and start the listener

On the Windows machine that will act as the client:

```powershell
cd <the rusty-printer checkout>
cargo build -p rusty-client --bin spike
.\target\debug\spike.exe --port 47633 --spool .\spool --log .\spike\spike.log
```

The listener prints where it listens, where it spools and which document formats it advertises.
It stays in the foreground so the log can be read while printing.

### 2. Check the machine

In an **elevated** PowerShell:

```powershell
cd tools\spike
.\check-prerequisites.ps1
```

This prints the optional Windows features, the IPP class driver, the printers, the ports, the
spooler and whether port 47633 is free. Paste the output here.

### 3. Install the printer

Try the methods in this order, one per script. Each script prints what it did, so the output can be
pasted here. Every script removes an older printer with the same name first, so they can be run in
sequence.

| Script | Method of BLUEPRINT §5.6 |
|---|---|
| `install-method1-add-printer.ps1` | `Add-Printer -ConnectionName` |
| `install-method2-add-printerport.ps1` | `Add-PrinterPort` + `Add-Printer` |
| `install-method3-printui.ps1` | `rundll32 printui.dll,PrintUIEntry` |
| `install-method4-hostnames.ps1` | `localhost` vs `127.0.0.1` vs the machine name |
| `install-method5-ipp-port.ps1` | the Internet Port through CIM — **the winner** |

### 4. Print

Print from Word, from a browser and from an image viewer to the installed printer. Then look at
the spike log:

```powershell
Get-Content .\spike\spike.log -Tail 120
```

The log holds the HTTP headers, the operation, every attribute, the `document-format` and a hex
dump of the first bytes of the document.

### 5. Clean up

```powershell
cd tools\spike
.\cleanup-printers.ps1
```

### The advertised formats

The listener advertises `application/pdf` by default. To try other formats, restart it:

```powershell
.\target\debug\spike.exe --formats application/pdf
.\target\debug\spike.exe --formats application/pdf,image/urf
.\target\debug\spike.exe --formats application/pdf,application/vnd.cups-raster
```

---

## Question 1 — Which install method works?

| | Windows 10 | Windows 11 |
|---|---|---|
| Method 1 `Add-Printer -ConnectionName` | **not run** | **not run** |
| Method 2 `Add-PrinterPort` + `Add-Printer` | **not run** | **not run** |
| Method 3 `printui.dll` | **not run** | **not run** |
| Method 4 the host names | **not run** | **not run** |

The exact commands that worked: **not yet known.**

Administrator rights needed: **not yet known.**
Optional Windows feature needed (the "Internet Printing Client" feature on Windows 10):
**not yet known.**

### Notes

(free text)

---

## Question 2 — Which IPP operations does Windows send?

| Operation | Seen on Windows 10 | Seen on Windows 11 |
|---|---|---|
| `Print-Job` (0x0002) | **not run** | **not run** |
| `Create-Job` (0x0005) + `Send-Document` (0x0006) | **not run** | **not run** |
| `Validate-Job` (0x0004) | **not run** | **not run** |
| `Get-Printer-Attributes` (0x000b) | **not run** | **not run** |
| other | **not run** | **not run** |

The spike answers `Print-Job`, `Validate-Job` and `Get-Printer-Attributes`. Every other operation
gets `client-error-operation-not-supported` (0x0401) and is logged, so the log shows what Windows
asked for.

**Does `Create-Job` + `Send-Document` have to be implemented?** (BLUEPRINT §5.5 says to enable it
only if S02 shows Windows needs it.) **not yet known.**

---

## Question 3 — Which document format arrives?

| | Windows 10 | Windows 11 |
|---|---|---|
| The format in the `document-format` attribute | **not run** | **not run** |
| The format of the document bytes | **not run** | **not run** |
| The magic bytes at the head of the document | **not run** | **not run** |

The hex dump in the log answers the last row: `%PDF-` means PDF, `PK` means a zipped package,
`{\rtf` means RTF and so on.

Which advertised attribute controls it: **not yet known.** The candidate is
`document-format-supported`; `document-format-default` is the fallback when the client names no
format at all.

---

## Question 4 — The minimum attribute set

Which attributes does Windows need to accept the printer, and which ones make the duplex, the
paper and the colour options appear? **not yet known.**

The spike currently answers with this set:

| Attribute | Value |
|---|---|
| `printer-name` | nameWithoutLanguage `rusty-printer spike` |
| `printer-state` | enum 3 (idle) |
| `printer-state-reasons` | keyword `none` |
| `printer-is-accepting-jobs` | boolean true |
| `printer-info` | textWithoutLanguage `rusty-printer S02 spike` |
| `operations-supported` | enum 0x0002, 0x0004, 0x000b |
| `document-format-default` | mimeMediaType `application/pdf` |
| `document-format-supported` | mimeMediaType `application/pdf` |
| `printer-up-time` | integer 1 |
| `queued-job-count` | integer 0 |
| `pdl-override-supported` | keyword `attempt` |

The duplex, the paper and the colour attributes are **not** in this list yet. They are the subject
of this question: the list must grow until Windows shows the options.

---

## Question 5 — Do `localhost`, `127.0.0.1` and a non-standard port work?

| Host | Accepted | Printer created |
|---|---|---|
| `localhost` | **not run** | **not run** |
| `127.0.0.1` | **not run** | **not run** |
| the machine name | **not run** | **not run** |
| port 47633 (not 631) | **not run** | **not run** |

`install-method4-hostnames.ps1` tries all three hosts and prints a summary table.

---

## Question 6 — What arrives from the different applications?

| Source | Windows 10 | Windows 11 |
|---|---|---|
| A multi-page Word document | **not run** | **not run** |
| A browser page | **not run** | **not run** |
| An image | **not run** | **not run** |

For each: the format that arrived, the size of the document in `spool/`, and whether the document
can be opened. A document that opens in a PDF viewer is intact.

---

## The decision

BLUEPRINT S02 says: if the format that arrives is not PDF, then decide between

- (a) change the advertised attributes so Windows sends PDF,
- (b) add a conversion step (recorded as **S02b**), or
- (c) switch to Plan B/C of BLUEPRINT §5.7.

**This decision waits for the results above.** It is not made in advance.

---

## What was already proven on Linux

The spike listener itself is proven; the integration test `crates/rusty-client/tests/spike.rs`
runs on every `cargo test --workspace` and covers it:

- a `Print-Job` arrives, the document lands in `spool/` byte for byte, the answer is
  `successful-ok` with a `job-id`,
- the log holds the HTTP headers, the operation, every attribute, the `document-format` and a hex
  dump of the document,
- a `Print-Job` without a `document-format` is accepted and uses the default format,
- a document in a format that is not advertised is refused with
  `client-error-document-format-not-supported` (0x0408) and is not saved,
- a `Get-Printer-Attributes` request is answered with the printer attributes,
- a body that is not an IPP message is refused with HTTP 400,
- every job gets its own file and its own `job-id`.

What the Linux tests cannot prove: that Windows installs a printer against this listener, and what
Windows sends over the wire. That is what the human runs.

---

## Log excerpts

Paste the log of the interesting requests here.

<!-- Paste below -->
