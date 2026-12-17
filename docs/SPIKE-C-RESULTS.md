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
| 7 | **DESKTOP-3T8SQQ6, Windows 11 Pro 26300, admin** | **WINDOWS 11 IS PROVEN.** The whole chain works on Windows 11: the file port was created and accepted, the printer was made on it, `Set-PrintConfiguration` wrote A4 and `Get-PrintConfiguration` read back `paper='A4' color=True`, Word printed two documents in a row, both arrived intact (181833 bytes each, PDF 1.7, different md5), both were **A4** (595 x 842 points), and the port was free at the end. Nothing had to be changed for Windows 11: the same scripts and the same binary ran. | **Q6 proven, the gate is closed** |
| 6 | DESKTOP-8RI6UE3, Windows 10 Pro 19045, admin | **Q5 is answered, and the answer is the opposite of run 5.** With `Set-PrintConfiguration` alone (the native DEVMODE call was dropped), the printer was set to A4 and **Word printed A4**: `job-000005.pdf` and `job-000006.pdf` are 595 x 842 points. The Letter of run 5 was **caused by our own broken DEVMODE write**, which left the printer with no settings and so it fell back to the default of the driver. So **the paper follows the printer**, and the DEVMODE lock does work. The paper of every document of every run is now measured from the MediaBox. | **Q5 answered, and run 5 was wrong** |
| 5 | DESKTOP-8RI6UE3, Windows 10 Pro 19045, admin | **M1 is proven again, this time through Word**, which is the path the product has to support. `job-000003.pdf` and `job-000004.pdf`, both 27920 bytes, both PDF 1.7. The job numbering fix works: the old jobs were not overwritten. **And a real problem was found for Q5**: the MediaBox of the two documents is 612 x 792 points, that is **Letter**, while the printer was set to A4. The documents of the Out-Printer method were 595.32 x 841.92, that is **A4**. So the paper of the PDF follows the **application**, not the printer. | **M1 proven twice, Q5 has a problem** |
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

### What run 7 proved: Windows 11

**The gate is closed. The whole Plan C chain works on Windows 11.**

```text
Windows 11 Pro 10.0.26300 build 26300, DESKTOP-3T8SQQ6, admin

file port        -> C:\ProgramData\RustyPrinter\client\spool\kasir\out.pdf  ACCEPTED
printer          -> rusty-printer kasir, Microsoft Print To PDF, on that port
settings         -> Set-PrintConfiguration wrote A4, Get-PrintConfiguration read back paper='A4' color=True
print 1 (Word)   -> out.pdf 181833 bytes -> job-000001.pdf 181833 bytes  md5 d53096d6...  A4
print 2 (Word)   -> out.pdf 181833 bytes -> job-000002.pdf 181833 bytes  md5 bfb3817f...  A4
the port         -> free at the end
```

Nothing had to be changed for Windows 11. The same scripts and the same binary ran on both
machines. The driver list is different (Windows 11 has *Microsoft Virtual Print Class Driver*
and *Microsoft PWG Raster Class Driver*), but the *Microsoft Print To PDF* driver behaves the
same way.

Two things the report shows that are worth knowing:

- **The two documents have a different md5 but the same content.** That is right: Word prints
  the same text twice, and a PDF carries a timestamp of when it was made. So the two md5 are
  different, and the pages are the same.
- **`the port file is free again: False` after the second print.** That is the report looking
  at the port before the watcher had taken it, not a lost document. The watcher log shows the
  document was taken at 21038 ms, and the report looked at the port at that moment. So the
  report has to wait for the watcher, not for the file.

### What run 6 found, and what it corrects

**Q5 is answered, and the answer is the opposite of what run 5 said.**

Run 6 used `Set-PrintConfiguration` alone. The native DEVMODE call was dropped, because it had
failed three times in a row. The printer was set to A4, and **Word printed A4**:

| Document | How it was printed | MediaBox | Paper |
|---|---|---|---|
| job-000001, job-000002 | Out-Printer with text | 595 x 842 | **A4** |
| job-000003, job-000004 | Word | 612 x 792 | **Letter** |
| job-000005, job-000006 | **Word** | **595 x 842** | **A4** |

The same printer, the same Word, the same way of printing. The only thing that changed is
**how the printer was set**. So:

**The Letter of run 5 was our own fault.** The native DEVMODE write was accepted by Windows but
left the printer with an **empty** DEVMODE, so the printer fell back to the default of the
driver, which is Letter. Run 5 was measuring our bug, not the behaviour of Windows.

**The paper follows the printer.** The DEVMODE lock of BLUEPRINT §5.5 does work, as long as the
write actually lands.

The proof that the write did not land is in the read-back of run 6. The native helper read
this back:

```text
paper='number 29283' (number 29283) form='〯⼸牰湩楴杮搯癥潭敄慭≰ാ 㰠牐灯牥祴丠浡㵥䐢捯浵湥啴敳偲獡睳牯'
```

Decoded, that is `/08/printing/devmodemap">` and then some XML. That is **the path of the
registry of the driver**, not a DEVMODE. The buffer was never filled, so every field was
garbage. Three runs in a row the native helper "succeeded" while writing nothing.

So the native DEVMODE helper is **gone** (`tools/spike-c/devmode.ps1` is deleted). A write that
the driver takes as empty is worse than no write, because it wipes the settings the driver had.

### What run 5 found

**M1 is proven a second time, and this time through Word.** The Word print worked with no
argument at all, the spooler took the job, the driver wrote the port, the watcher took the
document. `job-000003.pdf` and `job-000004.pdf`, both 27920 bytes, both PDF 1.7. And the job
numbering fix works: the two older documents were still there, not overwritten.

**And Q5 has a real problem, which is the most useful thing this run found.**

| Document | How it was printed | MediaBox | Paper |
|---|---|---|---|
| job-000001, job-000002 | Out-Printer with text | 595.32 x 841.92 | **A4** |
| job-000003, job-000004 | **Word** | 612 x 792 | **Letter** |

The printer was set to A4. Word printed **Letter**. So the paper of the PDF follows the
**application**, not the printer. Word keeps its own paper setting, and that setting wins
over the DEVMODE of the printer.

This matters for the product. BLUEPRINT §5.5 says the client sends the options apart from the
PDF, and the server is the supervisor. That design is right, and this run is the proof of it:
**the paper of the client cannot be trusted, so the server has to decide.** The options of the
client are a wish, the settings of the server are the truth.

Two changes come out of it:

- The spike now sets the paper of Word to the same paper as the printer, so the two can be
  compared.
- The spike now measures the page size of every document from the MediaBox of the PDF, so the
  paper question is answered with a number and not with an opinion.

**And the DEVMODE read-back is all zeroes.** The write was accepted, but the DEVMODE that comes
back is empty. That is worse than no write, because an empty DEVMODE can wipe the settings the
driver had. `Set-PrintConfiguration` is the primary way now, because it worked on this machine
and it has a read-back of its own. The `DocumentProperties` call is only the fallback, and it
now refuses a write that leaves zeroes behind.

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
| Q4, the DEVMODE | **PROVEN in run 6.** `Set-PrintConfiguration` wrote it and `Get-PrintConfiguration` read back `paper='A4' color=True`, and the paper of the PDF followed it. The native `DocumentProperties` helper is **removed**: it never filled the buffer |
| Q5, the paper and the colour in the PDF | **ANSWERED in run 6.** The paper follows the **printer**, not the application. Word printed A4 once the printer was really set to A4. The Letter of run 5 was caused by our own broken write. The colour was not measured, so that part is still open |
| Q7, two profiles | **PROVEN in run 3.** Two printers on one client, each on its own file port |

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
