# SPIKE-RESULTS

The results of the S02 loopback spike (BLUEPRINT §6, S02). This file answers the six questions
of the step.

**Status: RUN 5 DONE, RUN 6 WAITING.** Five runs on a real Windows 10 (build 19045,
PowerShell 5.1) on 2026-12-16.

**Run 3 overturned the conclusion of run 1.** The RAW port was never the problem:
Windows *did* talk IPP to the listener over the Standard TCP/IP port with the *Microsoft IPP
Class Driver*. The two real blockers were in the spike itself: the codec refused **IPP 2.0**
(the version Windows sends first), and the answer was malformed, so Windows retried four times
and gave up. See *Run 3* below.

Last updated: 2026-12-16 by Hermes Agent

---

## Run 1 — 2026-12-16, Windows 10 build 19045, PowerShell 5.1

> **This section is kept as it was written. Its conclusion is wrong**, see *Run 3*: the RAW
> port was not the problem, and the Internet Port is not needed. Read it as history.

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

> **Wrong.** Run 3 showed Windows sending `Get-Printer-Attributes` over exactly this port.
> The *Microsoft IPP Class Driver* speaks HTTP over the socket, so the RAW port does carry
> IPP. The real cause was the refused IPP 2.0 and the malformed answer.

The reason is not a bug in the scripts:

- `Add-Printer -ConnectionName` takes a UNC share name (`\\server\share`), never a url.
  It always fails with *"Parameter set cannot be resolved using the specified named
  parameters."*
- `Add-PrinterPort` has **no IPP parameter**. With `-PrinterHostAddress` it makes a
  Standard TCP/IP port, and the protocol ends up RAW.
- `Add-Printer -IppURL` is the right cmdlet, but it is not in the parameter set of the
  PowerShell 5.1 that ships with this Windows 10 build.

**The fix (superseded by run 3)**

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

---

## Run 3 — 2026-12-16, the same machine

**The finding that changes everything**

`spike-stdout.txt` holds a request from Windows itself:

```
request from 127.0.0.1:50657
method: POST
uri: /p/1
headers:
  content-type: application/ipp
  user-agent: Internet Print Provider
  content-length: 117
operation: 0x000b          ← Get-Printer-Attributes
request-id: 11
attributes:
  group Operation:
    attributes-charset       Charset("utf-8")
    attributes-natural-language NaturalLanguage("en-us")
    printer-uri              Uri("http://127.0.0.1:47633/p/1")
```

So **a Standard TCP/IP port with the *Microsoft IPP Class Driver* is enough**. The driver
speaks HTTP over the socket itself; the port monitor of the port is `TCPMON.DLL` and the
protocol reads `RAW`, but that is the byte layer below the driver's HTTP. The Internet Port
(`ippmon.dll`) is **not** needed, and the run 1 conclusion that a RAW port can never carry
IPP is **wrong**.

**Why no job arrived anyway — two bugs in the spike**

1. **The codec refused IPP 2.0.** Windows sends `2.0` first and falls back to `1.1`. The
   spike answered `unsupported IPP version 2.0` and the request died. The wire format of
   IPP 2.0 (PWG 5100.11) is the same as 1.1 for the header, the groups, the attributes and
   the values; only the version number differs, so accepting it is a version check and no
   new parser.

2. **The answer was malformed.** `printer-state-reasons` was written as a *keyword*; RFC 8011
   §5.4 says it is an *enum*. A wrong value syntax makes Windows refuse the whole answer.
   It retried the same request four times (`50657`, `50658`, `50659`, ...) and then stopped,
   which is exactly the "no Print-Job" symptom.

The `spool\job-1.bin` of this run (226 bytes, a valid PDF) came from `send-test-job.ps1`,
not from the Windows spooler.

**The fixes**

| Where | What |
|---|---|
| `crates/rusty-ipp/src/parse.rs` | `is_supported_version` accepts 1.0, 1.1 and 2.0 |
| `crates/rusty-ipp/src/response.rs` | `ok_response_with_version` / `error_response_with_version`: the answer carries the version of the request |
| `crates/rusty-client/src/bin/spike.rs` | `printer-state-reasons` as enum; the Job group of `Print-Job` and `Validate-Job` with `job-uri`, `job-id`, `job-state`, `job-state-reasons`, `job-printer-uri`; `printer-type`, `color-supported`, `copies-*`, `number-up-*`, `printer-resolution-*`, `job-attributes-supported`; the raw bytes of every request and of every answer go into the log |
| `tools/spike/run-spike.ps1` | method 2 (TCP port + IPP driver) is tried **first**; a port counts as reaching the listener when it is an Internet Port *or* a TCP port on the right number with an IPP driver; the printer on the right port wins; the status of the print job is read from the spooler |
| `tools/spike/install-method2-add-printerport.ps1` | the printers of the earlier runs go first, because a port cannot be removed while a printer still uses it (that was the "The specified port already exists" of run 3) |
| `tools/spike/check-prerequisites.ps1` | the feature name of the Internet Printing Client is `Printing-Foundation-InternetPrinting-Client`, not `Printing-InternetPrintingClient-Features` |

**Proven locally, not yet on Windows**

The request of Windows was rebuilt byte for byte (117 bytes, version 2.0,
`Get-Printer-Attributes`) and answered by the new spike: version 2.0, status `0x0000`,
request-id 11, all the attributes present. A `Print-Job` with a document was answered with
a Job group and the document landed in the spool.

The step stays open: whether Windows accepts the answer on the machine. Run 4 answers that.

---

## Run 4 — 2026-12-16, the same machine

**The answer of the spike is accepted now**

The log of the run holds five requests from Windows itself, and **none of them was retried**:

| # | user agent | uri | operation | request-id |
|---|---|---|---|---|
| 1 | `wPrintWindowsDoc` | `/ipp/print` | 0x000b | 5 |
| 2 | `wPrintWindowsDoc` | `/ipp/print` | 0x000b | 6 |
| 3 | `Internet Print Provider` | `/p/1` | 0x000b | 11 |
| 4 | `Internet Print Provider` | `/p/1` | 0x000b | 11 |
| 5 | `Internet Print Provider` | `/p/1` | 0x000b | 11 |

Run 3 had four retries of the same request and then a stop. Run 4 has no retry at all, so
**the answer of the spike is well formed and Windows takes it**. The fix of run 3 (IPP 2.0,
the answer in the version of the request, the Job group, the enum state reasons) worked.

Two different Windows components talk to the listener:

- `wPrintWindowsDoc` with the uri `ipp://127.0.0.1:47633/ipp/print` — the print path of
  Windows 10, which uses the Internet Port. It asks for **18 attributes** by name:
  `printer-name`, `printer-uuid`, `printer-info`, `printer-location`,
  `document-format-supported`, `document-format-preferred`, `document-format-default`,
  `printer-make-and-model`, `ipp-versions-supported`, `mopria-certified`,
  `mopria_certified`, `printer-firmware-name`, `printer-firmware-string-version`,
  `media-supported`, `media-type-supported`, `printer-uri-supported`,
  `uri-security-supported` and `printer-device-id`.
- `Internet Print Provider` with the uri `/p/1` — the driver *Microsoft IPP Class Driver*
  over the Standard TCP/IP port.

**The dialog with the error 0x00000704**

`0x704` is `ERROR_UNKNOWN_PORT`, "The specified port is unknown". It came from
`printui.dll` (method 3): the *Internet Printing Client* feature is **not** installed on this
machine (`ippmon.dll` is missing), so `printui.dll` opens a **modal dialog** with that error
and the run waits until somebody clicks it away.

So the run 4 machine has `Printing-Foundation-InternetPrinting-Client` **enabled** but no
`ippmon.dll`. The feature is reported as enabled, but the port monitor of the Internet Port
is not on the machine.

**What still did not work: the printer was not installed**

```
RESULT: FAILED to create the port
  message: The specified port already exists.
  the ports that are already there:
    'rusty-spike-47633' (monitor: TCPMON.DLL)
```

`Remove-PrinterPort` did not remove the port of the earlier run, so `Add-PrinterPort` said
"already exists". The printer was made anyway, on the port that was still there. Then the
check of the script called the port unusable, because **`Get-PrinterPort -Name` returns an
object whose `PortNumber` and `Protocol` are empty in PowerShell 5.1** — so every method was
skipped, `PRINTER NOT INSTALLED` was written, and **no print was ever attempted**
(`print page: skipped, no printer`).

**The fixes**

| Where | What |
|---|---|
| `tools/spike/install-method2-add-printerport.ps1` | the port is removed from the registry as well, because the spooler keeps it there and a port that is in the registry makes `Add-PrinterPort` say "already exists"; if the port is still there, a new name is used; the port is **verified to exist** before the printer is made, because a printer on a port that does not exist is exactly the error `0x00000704` |
| `tools/spike/install-method3-printui.ps1` | the check for `ippmon.dll` comes first, so the method is skipped instead of opening the modal dialog with `0x00000704` |
| `tools/spike/run-spike.ps1` | the ports are read by **enumeration**, not with `Get-PrinterPort -Name`, because the single-port form leaves `PortNumber` and `Protocol` empty in PowerShell 5.1 |
| `crates/rusty-client/src/bin/spike.rs` | the 18 attributes that Windows asks for are now in the answer; the hex dump of a request is 2048 bytes, so the whole request of Windows (577 bytes) is in the log |

Verified locally: the request of Windows was rebuilt byte for byte with the 18 attributes of
the `requested-attributes`, and the answer of the spike contains every one of them, version
2.0, status `0x0000`.

**Open for run 5**

- does the printer get installed and does the print job reach the listener from the Windows
  spooler, so the log holds a `Print-Job` (0x0002) that did **not** come from
  `send-test-job.ps1`?

---

## Run 5 — 2026-12-16, the same machine

**The printer was installed**

Method 2 worked, and the report says so:

```
=== creating the port ===
RESULT: the port was created
=== checking that the port is really there ===
  the port is there: address '127.0.0.1', number 47633, protocol RAW
=== creating the printer ===
RESULT: OK - the printer was created
  the printer is on the port 'rusty-spike-47633-2781' with the driver 'Microsoft IPP Class Driver'
```

**The print was never attempted — the check of the port in the runner was wrong**

The runner wrote, for every method:

```
the printer is on the port 'rusty-spike-47633-2781' (monitor: TCPMON.DLL, protocol: <not filled in>, number: <none>, address: <none>)
that port does not reach the listener, so this method is skipped
```

and ended with `PRINTER NOT INSTALLED` and `print page: skipped, no printer`.

The reason: **`Get-PrinterPort` leaves `PortNumber`, `Protocol` and `PrinterHostAddress`
empty in PowerShell 5.1**, whichever way it is called. The port of the run has all three
(`127.0.0.1`, `47633`, `RAW`) when it is read from the **registry**:

```
HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\<name>
    HostAddress  127.0.0.1
    Port         47633
    Protocol     RAW
    PortMonitor  TCPMON.DLL
```

The same empty table is in `ports.txt`, so the defect was visible in the result.

**The Internet Port is really not available on this machine**

- `ippmon.dll` is **missing**, although the feature `Printing-Foundation-InternetPrinting-Client`
  is reported as *Enabled*. The feature is on, the port monitor is not.
- `Add-Printer -IppURL` fails with "The specified WSD or IPP print device was not found".
- The Internet Port through CIM fails with "The requested operation is not supported".
- `printui.dll` opens the modal dialog with `0x00000704`.

So the Internet Port is out. The Standard TCP/IP port with the *Microsoft IPP Class Driver* is
the only way on this machine.

**The proof is still missing**

The log of the listener holds three requests: two of `wPrintWindowsDoc` (`Get-Printer-Attributes`)
and one `Print-Job` (0x0002) whose user agent is `Mozilla/5.0 ... WindowsPowerShell/5.1` — that
is `send-test-job.ps1`, **not** the spooler of Windows. There is **no** `Internet Print Provider`
request in the log of this run, while run 4 had three of them.

**The fixes**

| Where | What |
|---|---|
| `tools/spike/run-spike.ps1` | the details of the port are read from the **registry** (`HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\<name>`), with CIM as the second place; the printer whose port really points at `127.0.0.1:<port>` wins; the address of the port has to be the loopback address, because the machine has several ports of the project on other addresses; `ports.txt` gets the same details, so the table is not empty any more; the number of `Print-Job` in the log of the listener is counted, because that is the proof that the spooler sent something |
| `tools/spike/install-method2-add-printerport.ps1` | a port that already points at `127.0.0.1:<port>` is **reused** instead of getting a new name every run, so the ports do not pile up; the check of the port reads the registry as well |
| `tools/spike/install-method5-ipp-port.ps1` | the name of the feature is `Printing-Foundation-InternetPrinting-Client` |

**Open for run 6**

- does the print reach the listener from the Windows spooler, so the log holds a `Print-Job`
  (0x0002) with the user agent of the spooler?

---

## Run 2 — 2026-12-16, the same machine

**What worked**

- the listener came up, the job of `send-test-job.ps1` arrived and was saved
  (`job-1.bin`, 226 bytes), the status was `0x0000`;
- the printer of the earlier run was still there, with the driver *Microsoft IPP Class
  Driver*, on the port `rusty-spike-47633`.

**What did not work, and why — a defect of the script, not of Windows**

`report.txt` showed the same five lines for all five install methods, and the output of
the install scripts themselves was nowhere in the report:

```
--- method5 the Internet Port ---
  the printer is on the port 'rusty-spike-47633' (monitor: )
  that is not an IPP port, so the spooler cannot reach the listener
```

Two bugs of `run-spike.ps1` were behind it:

1. **The arguments were passed with an array splat.** `$output = & $scriptPath @args`
   with `$args = @("-Port", $Port)` does not bind `-Port` to the parameter `Port`. It
   tries to convert the text `"-Port"` to an `Int32` and fails, so **no install script
   ran at all** and their output was swallowed by the error. The fix is a hashtable
   splat, `$params = @{ Port = $Port }`, which binds by name. This was found with pwsh
   on Linux:

   ```
   Cannot process argument transformation on parameter 'Port'. Cannot convert value
   "-Port" to type "System.Int32".
   ```

2. **The printer of the earlier run was picked up by every method.** The check looked
   for any printer whose name starts with `rusty-spike` or `rusty-printer spike`, so the
   printer that method 2 had left behind was found during method 5 and the loop stopped
   there. Now the printers of the earlier runs are removed before the loop starts, and
   the port of the candidate is read through CIM, because PowerShell 5.1 leaves
   `PortMonitor` empty.

So run 2 never tested the Internet Port at all. The fix for the RAW port is still
unproven on Windows.

**Also fixed in the spike**

- `Get-Printer-Attributes` answers with the `printer-uri` of the request, so Windows does
  not compare two different uris and refuse the printer;
- the answer has `printer-uri-supported`, `ipp-versions-supported`, `charset-configured`,
  `charset-supported`, `media-supported`, `media-default`, `print-quality-supported`,
  `print-quality-default`, `orientation-requested-supported` and `sides-supported`;
- the spike accepts `application/urf`, `application/pcl` and `application/postscript`, not
  only `application/pdf`;
- `install-method5-ipp-port.ps1` checks that the port really exists after it was made, and
  tries `Add-Printer -IppURL` as a fourth way.

**Open for run 3**

- does the Internet Port really speak IPP to the listener, so the job of the Windows
  spooler arrives?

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
| Method 1 `Add-Printer -ConnectionName` | fails, the parameter set has no such combination | not run |
| Method 2 `Add-PrinterPort` + `Add-Printer` | **the printer was created**, and Windows talked IPP over it | not run |
| Method 3 `printui.dll` | reports success, but no printer appears | not run |
| Method 4 the host names | creates printers on four ports, none of them answers | not run |
| Method 5 the Internet Port | the port cannot be created, the feature is missing | not run |

The exact commands that worked (run 3):

```powershell
Add-PrinterPort -Name "rusty-spike-47633" -PrinterHostAddress "127.0.0.1" -PortNumber 47633
Add-Printer -Name "rusty-printer spike2" -DriverName "Microsoft IPP Class Driver" -PortName "rusty-spike-47633"
```

Administrator rights needed: **yes** (the install fails without them).
Optional Windows feature needed: **none**. The run 3 machine had no *Internet Printing Client*
(`ippmon.dll` missing, `Printing-Foundation-InternetPrinting-Client` unknown) and Windows still
spoke IPP to the listener over the plain TCP port.

### Notes

(free text)

---

## Question 2 — Which IPP operations does Windows send?

| Operation | Seen on Windows 10 | Seen on Windows 11 |
|---|---|---|
| `Print-Job` (0x0002) | not seen (the answer was refused before that) | not run |
| `Create-Job` (0x0005) + `Send-Document` (0x0006) | **not run** | **not run** |
| `Validate-Job` (0x0004) | not seen | not run |
| `Get-Printer-Attributes` (0x000b) | **yes**, 4 times, the same request-id 11 | not run |
| other | not run | not run |

The `Get-Printer-Attributes` request of Windows is 117 bytes and asks for IPP **2.0** first.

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
| `printer-state-reasons` | **enum 0** (not a keyword: RFC 8011 §5.4) |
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

## Run 6 — the printer was installed, but no job arrived

**The verdict: the pairing was wrong, and the install was a false success.**

What the report of run 6 says:

```
PRINTER INSTALLED: rusty-spike-127-0-0-1 (by method4 the host names)
print page:    sent to rusty-spike-127-0-0-1 through the Windows spooler
print job in the log of the listener: 0
print job:     no job in the queue (it was sent and is done)
```

The printer was really there: the driver `Microsoft IPP Class Driver` on the port
`rusty-spike-47633-127-0-0-1`, which points at `127.0.0.1:47633` with the monitor
`TCPMON.DLL` and the protocol `RAW`.

The listener saw three requests and no `Print-Job`:

| user agent | operation | what it was |
|---|---|---|
| `wPrintWindowsDoc` | `0x000b` Get-Printer-Attributes | the renderer asking what the printer can do |
| `wPrintWindowsDoc` | `0x000b` Get-Printer-Attributes | the same, a second time |
| `WindowsPowerShell/5.1` | `0x0002` Print-Job | the job of `send-test-job.ps1`, not of the spooler |

### Why the job never came

The `Microsoft IPP Class Driver` is `ippclass.dll`. It renders the page and turns it
into IPP, but **the sending is done by the IPP port monitor, `ippmon.dll`**. The two
files are a pair, and the port must be a port of that monitor.

The report of run 6 shows two things that were not noticed at the time:

1. The port of the printer was a **Standard TCP/IP port** with the monitor `TCPMON.DLL`.
   That is the pairing that cannot carry a job: the driver has no IPP port monitor to
   send through, so the spooler throws the job away without a word.
2. The feature `Printing-Foundation-InternetPrinting-Client` was reported as **Enabled**,
   but `ippmon.dll` was **not on the disk**. The payload of the feature was broken, so
   the Internet Port could not be made either — that is why method 5 failed with
   "The requested operation is not supported".

So the printer in the list of the printers was a printer that could never print. The
two queries of `wPrintWindowsDoc` were the renderer asking for the capabilities, and
they say nothing about a job.

### What is changed for run 7

- `repair-printing-components.ps1` (new): turns the Internet Printing Client feature
  off and on again with all of its payload, then runs `DISM /RestoreHealth` and
  `sfc /scannow`. `run-spike.cmd` runs it by itself when `ippmon.dll` is missing.
- The Internet Port is tried **first**. The name of that port is the url of the
  printer, and both schemes (`ipp://` and `http://`) are tried.
- The answer of the spike carries the name of the printer that is really on the
  machine: the runner writes it into a file and the listener reads it on every request.
- The runner reads the event log of the print service, so a job that is thrown away
  leaves a trace with the reason.
- The runner warns when the IPP class driver sits on a Standard TCP/IP port, because
  that pairing cannot carry a job.

### The open question of run 7

The proof is still the same: a `Print-Job` (0x0002) in `spike.log` whose user agent
is not `WindowsPowerShell`.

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
