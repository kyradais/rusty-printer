# S02b — the Plan C spike results

The gate that replaces S02. Until it passes, S03–S12 stay blocked.

**The rule of this document: no answer is written down that was not observed on a real Windows
machine.** Every line marked `WAITING FOR THE HUMAN` is still open.

## The six questions of S02b

| # | Question | Why it matters | Status |
|---|---|---|---|
| Q1 | Does the *Microsoft Print To PDF* driver write straight to the file path of the port, without the "Save Print Output As" dialog? | If it asks the user, the whole intake is unusable | WAITING FOR THE HUMAN |
| Q2 | Which pickup pattern does the driver allow: rename, exclusive open, or neither? | §5.5 depends on it | WAITING FOR THE HUMAN |
| Q3 | Do two jobs in a row arrive intact and separated? (M1) | The file port is one fixed path, so the second job overwrites the first | WAITING FOR THE HUMAN |
| Q4 | Can the DEVMODE of the printer be read and written, and does it survive a reboot? (M8, M5) | The paper, the colour and the copies are locked there | WAITING FOR THE HUMAN |
| Q5 | Does the PDF carry the paper, the orientation and the colour the user chose? (M4) | They are baked into the PDF; the server recovers them by overriding | WAITING FOR THE HUMAN |
| Q6 | What is different on Windows 11? (M6) | The driver and the spooler differ between the two | WAITING FOR THE HUMAN |
| Q7 | Can two profiles live on one client at the same time, each with its own file port? (M10) | The user picks the destination by picking the printer | WAITING FOR THE HUMAN |

## What is already proven on Linux (the watcher itself)

These are the parts of the spike that do not need Windows. They are green.

| Check | Result |
|---|---|
| The watcher notices a file that appears in the port | works |
| The watcher takes a finished document and frees the port | works |
| The document is **moved**, not copied, so it can never be read half-written | works |
| Three documents in a row, each intact and separated (`job-000001.pdf`, `job-000002.pdf`, `job-000003.pdf`) | works |
| Two profiles at the same time, each with its own folder and its own document | works |
| The first bytes of every document are checked, so a file that is not a PDF is visible | works |

`crates/rusty-client/src/spool.rs` holds the logic, with the unit tests next to it.

**What the Linux run cannot prove:** the part that decides whether a file is *complete*. On Linux
only the size check works. On Windows the writer holds a handle on the file while it writes it, so
the watcher opens the file with a share mode of 0 and gets a sharing violation until the write is
done. That signal is the authoritative one and it **only exists on Windows**.

## How to run it

See `tools/spike-c/README-WINDOWS.md`. The short version:

```powershell
cd C:\spike-c
.\run-spike-c.ps1 -ProfileId kasir
```

Send back the `result` folder.

## The runs

| Run | Machine | What it showed | Status |
|---|---|---|---|
| 1 | DESKTOP-8RI6UE3, Windows 10 Pro 19045, admin | **The file port WAS created**: `C:\ProgramData\RustyPrinter\client\spool\kasir\out.pdf` is in the list of the ports. So the answer to Q1 is promising: Windows accepted the full path of the file as a port name. But the script did not notice it, so the printer was never made and nothing was printed. Two script bugs, both fixed. | the transport is not proven yet |
| 4 | DESKTOP-8RI6UE3, Windows 10 Pro 19045, admin | **M1 IS PROVEN.** Two prints in a row, both documents arrived intact: `job-000001.pdf` and `job-000002.pdf`, both 51056 bytes, both PDF 1.7, both with a different md5, so they are two different documents. The port was free again afterwards. The **exclusive open worked too**: the report says `the file is LOCKED, so the spooler is still writing it`, so the authoritative signal of BLUEPRINT §5.5 is real on Windows. | **M1 proven, M7 proven** |
| 3 | DESKTOP-8RI6UE3, Windows 10 Pro 19045, admin | Two printers installed side by side, each on its own file port (`kasir\out.pdf` and `struk\out.pdf`) — **Q7 is answered**. But no new document arrived: the print went through `ShellExecute`, and that call has no 6 argument overload in the COM binder of PowerShell, so it threw, and the fallback (explorer) does nothing. The DEVMODE was still not written: `OpenPrinter` failed with the error 87, because the handle was not an out parameter. **The 5818 byte document of run 2 was NOT the test file** (the test file is 414 bytes, PDF 1.4); it was PDF 1.7, so the browser had rendered it. | the transport is proven, the automatic print is broken |
| 2 | DESKTOP-8RI6UE3, Windows 10 Pro 19045, admin | **THE TRANSPORT WORKS.** The printer was made on the file port, and a document arrived: `job-000001.pdf`, **5818 bytes**, PDF 1.7, taken out of the port by the watcher. The port was free again afterwards. What is still open: only **one** document arrived out of two prints, the DEVMODE could not be written, and the output of the print script was lost. | the transport is proven, the race is not |

### What run 2 proved

**The Plan C transport works.** The whole chain ran on a real Windows 10 machine:

```
ShellExecute "printto"  ->  the spooler  ->  the driver wrote
C:\ProgramData\RustyPrinter\client\spool\kasir\out.pdf  (5818 bytes, PDF 1.7)
                            ->  the watcher took it  ->  job-000001.pdf
```

The printer `rusty-printer kasir` was created on the file port with the *Microsoft Print To PDF*
driver, the document came out of the port, the watcher took it, and the port was free again.
That is the whole premise of Plan C, and it holds on real Windows.

### What run 4 proved

**M1 is proven. Two jobs in a row, both intact.**

```
print 1  ->  out.pdf 51056 bytes  ->  job-000001.pdf  51056 bytes  md5 f7733c37...
print 2  ->  out.pdf 51056 bytes  ->  job-000002.pdf  51056 bytes  md5 933fa8e5...
```

Both start with `%PDF-1.7`. Both are different documents, so nothing was lost and nothing was
overwritten. The port was free again at the end.

**The exclusive open works on Windows.** The report says `the file is LOCKED, so the spooler is
still writing it`, and only later `the file settled at 51056 bytes`. So the authoritative signal
of BLUEPRINT §5.5 is not a theory, it was seen on the machine.

**And a bug of our own was found by it.** The job number started at 1 on every start of the
watcher, and a rename on Windows overwrites the file that is already there. So the document of
run 2 was destroyed by run 4: `job-000001.pdf` held 5818 bytes before and 51056 bytes after.
Fixed in `spool.rs`: `next_job_id` looks at the folder and continues where it was left, and
`take` never overwrites a name that is taken. Two tests keep that true.

### What run 3 taught us

Three things, all of them about the scripts and not about Plan C:

1. **The document of run 2 was not the test file.** The test file is 414 bytes and PDF 1.4. The
   document that arrived was 5818 bytes and PDF 1.7. So the browser had rendered the file and
   handed a PDF of its own to the printer. That means the transport was proven, but **through the
   browser**, not through the driver alone. The automatic print has to be proven on its own.
2. **`ShellExecute` has no 6 argument overload in the COM binder of PowerShell.** The call threw
   every time. The `Start-Process -Verb printto` form and the `Word.Application` form are used now.
3. **`OpenPrinter` needs the handle as an out parameter.** Without it the call fails with the error
   87 (ERROR_INVALID_PARAMETER), which is why the DEVMODE was never written. Fixed in
   `tools/spike-c/devmode.ps1`.
4. **Two printers on one client, each on its own file port, both work.** `kasir\out.pdf` and
   `struk\out.pdf` were created and the printers were made on them. **Q7 is answered.**

### What is still open after run 2:**

| Question | State |
|---|---|
| Q1, does the driver write to the file path | **yes**, the document arrived. No "Save Print Output As" dialog appeared |
| Q2, which pickup pattern | the **rename** works on Windows. The exclusive open was never reported as LOCKED, so the size check is what decided it |
| Q3, two jobs in a row | **PROVEN in run 4.** Two prints in a row, two documents, both intact, different md5 |
| Q3b, the exclusive open on Windows | **PROVEN in run 4.** The report saw the file as LOCKED while the spooler wrote it |
| Q4, the DEVMODE | **not proven.** `Set-PrintConfiguration` failed on the `Collator` property and `PrinterSettings` said the printer was not valid. The settings were not written |
| Q5, the paper and the colour in the PDF | not checked yet, the settings were never written |
| Q7, two profiles | not tested yet |

### What run 1 taught us

Three facts that are now known:

1. **Windows accepts the full path of the file as a port name.** The port
   `C:\ProgramData\RustyPrinter\client\spool\kasir\out.pdf` is really on the machine.
   That is the whole Plan C premise, and it held.
2. **`Get-PrinterPort -Name` does not find it.** The port is in the list of the ports, but the
   lookup by name comes back empty, because the name is a path with backslashes. The lookup is
   now done by listing the ports and comparing the names.
3. **`Write-Host` does not go into the pipeline.** The install script said everything through
   `Write-Host`, so the caller captured nothing and the report showed only the exception. The
   install script now uses `Write-Output`.

The machine also has the *Microsoft Print To PDF* driver, the spooler runs, and two Epson
printers. It is a good machine for the test.

## The must-fix list that this spike has to prove

The full list is in `docs/DECISIONS.md` D-007. What belongs to this spike:

- **M1** — two jobs in a row both survive → Q3
- **M3** — copies > 1 does not destroy a document → the DEVMODE has `Copies = 1`
- **M4** — the paper and the colour the user chose are in the PDF → Q5
- **M5** — the printer survives a reboot → Q4
- **M6** — Windows 10 **and** Windows 11 → Q6
- **M8** — the DEVMODE is locked by the service → Q4
- **M10** — one printer per profile, each with its own file port → Q7
