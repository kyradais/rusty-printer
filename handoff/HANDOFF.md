# HANDOFF

> Live file. Always reflects the CURRENT state. History lives in CHANGELOG.md.

- Last updated: 2026-12-16 17:40 by Hermes Agent
- Branch: `main` | Last commit: see `git log -1` (the spike fix for the IPP port monitor, BL-003)
- Build/test state: green — `cargo build --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (12 suites green) and `cargo build --release --target x86_64-pc-windows-gnu -p rusty-client --bin spike` all pass

## In progress

**BL-004 (S03 — the print backend) is DONE.** It was proven on Windows on 2026-12-17.

- The `PrintBackend` trait, `SumatraBackend`, `FakePrintBackend`, the printer list through
  PowerShell and JSON, the supervisor of BLUEPRINT §5.4, the print options in `rusty-proto`, and
  `rusty-cli printers --json` / `rusty-cli print` are all written and tested.
- The tokens of SumatraPDF were taken from the documentation of SumatraPDF itself, not guessed.
- **Proven on Windows:** SumatraPDF finished with the exit code 0, the PDF came out whole
  (603063 bytes, `%PDF-1.7`), and **two copies of one page gave two pages**.
- The only part of the acceptance that is still open is the **duplex on a real printer**, because
  the *Microsoft Print To PDF* printer cannot print on both sides and the backend takes the
  duplex of the printer over the request. It belongs to S07, where the duplex of a job comes
  from the client.

BL-003 (S02) is closed and BL-014 (S02b) is done.

BL-003 (S02) is closed because it failed on purpose. Seven Windows runs showed that the IPP path
needs the optional Windows feature *Internet Printing Client* (`ippmon.dll`), and that file was
missing on the machine. The install was a false success: the printer was in the list and could
never print. The human moved to Plan C because of that.

BL-014 (S02b) is done. It passed on 2026-12-17 on **Windows 10 build 19045** and **Windows 11
build 26300**. The chain works on both, with no change to the scripts or the binary. All seven
questions of `docs/SPIKE-C-RESULTS.md` are answered with evidence.

The next item is **BL-005 (S04 — the server core: config, DB, TLS, pairing)**, and it waits for
the approval of the human.

### BL-004 (S03) is done; the duplex on a real printer is still open

The duplex can be tried on one of the EPSON printers of the machine, with:

```text
run-s03.cmd -RealPrinter "EPSON L3210 Series"
```

It is off by default, because it puts paper on a real printer. The answer goes into the report
by hand.

### BL-004 (S03) is waiting for a Windows run

1. The human downloads the **portable** SumatraPDF 3.6.1 64-bit:
   `https://www.sumatrapdfreader.org/dl/rel/3.6.1/SumatraPDF-3.6.1-64.zip`, unzips it, and
   puts `SumatraPDF-3.6.1-64.exe` next to `rusty-cli.exe` in the package, renamed to
   `SumatraPDF.exe`.
2. The human runs `run-s03.cmd` **as administrator** and sends back `result.zip`.
3. What the run has to show: the printers are listed, the print is done, and
   `printed\printed.pdf` is a PDF that starts with `%PDF`. The report has to say
   `the result is: PASSED`.
   - The number of pages is an **observation**, not the pass mark. The copies go into the
     DEVMODE of the printer, so it is the driver that decides whether they come out.
4. The duplex cannot be proven with the *Microsoft Print to PDF* printer, because it cannot print
   on both sides and the backend takes the duplex of the printer over the request. The duplex of
   a real printer is a manual test later.
5. **The first run of the package failed to parse.** `run-s03.ps1` had `$originalPort:` inside a
   string, which PowerShell refuses to parse, so the whole script was rejected before it ran.
   That is fixed, and the cause is fixed too: PowerShell 7.4.6 is on the build machine and
   `tools/check-ps-syntax.ps1` parses every script of `tools/` in CI. **Never send a PowerShell
   script to Windows without that check.**
   - The same parse error had hidden three more faults, all fixed: the lookup of the port
     (`Get-PrinterPort -Name` does not find a port whose name is a path), the way the printer is
     made (`Set-Printer -PortName` was never proven, so the test now makes a printer of its own,
     `rusty-s03-test`, with `Add-Printer` and removes it afterwards), and the test PDF (no table
     of offsets, and MuPDF is strict).
   - The printer of Windows is **never** touched by the test.

## Next steps (ordered, concrete)

1. **BL-003 (S02 — the loopback spike) is CLOSED and it failed on purpose.** Seven Windows runs
   showed that the IPP path needs the optional Windows feature *Internet Printing Client*
   (`ippmon.dll`), and that file was missing on the machine. The install was a false success: the
   printer was in the list and could never print. That is why the human moved to Plan C.
   - `crates/rusty-ipp` is **kept**, parked as a reference codec. It is not on the critical path.
   - `tools/spike/**` and `docs/SPIKE-RESULTS.md` stay in the repo as the record of why Plan A was
     dropped. They are not to be run again.
   - **Do not restart S02.** The path is closed by a decision, not by a missing answer.
2. **`docs/DECISIONS.md` D-007 is signed off (2026-12-16): the client intake path is Plan C.**
   Plan A is dropped, because it needs the optional Windows feature *Internet Printing Client*
   (`ippmon.dll`) and that file was missing on the machine of run 6. The three questions of the
   human (custom printer in Devices and Printers, the file overwrite race, the lost per-job duplex)
   and the must-fix list **M1–M9** are written down in D-007. **BLUEPRINT.md is rewritten to
   match** (§1, §3.1, §3.2, §3.3, §4, §5.1, §5.4, §5.5, §5.6, §5.7, D3, S01, S02, S07).
   - The duplex answer is cheap: a checkbox in the client tray, read by the client service, sent in
     the `X-Options` header. §5.1 and §5.4 already carry `sides` and the SumatraPDF `duplex`
     mapping, so the server needs no change.
   - **The options travel separately from the PDF** (the human's proposal, already the shape of
     §5.1). The server is the supervisor: it overrides what the real printer cannot do, and it
     returns what it really used in `X-Applied-Options` (M7). The client service locks the DEVMODE
     of the printer it installed (M8), and `X-Options` is validated strictly (M9).
3. **BL-014 (S02b — the Plan C spike) is DONE.** It passed on 2026-12-17 on **Windows 10 build
   19045** and **Windows 11 build 26300**, with seven Windows runs.
   - All seven questions of `docs/SPIKE-C-RESULTS.md` are answered with evidence.
   - The three findings that changed the design:
     1. **The paper of the PDF follows the printer**, not the application. The Letter of run 5 was
        caused by our own broken native DEVMODE write, which left the printer with no settings.
     2. **The native `DocumentProperties` helper never worked.** It was accepted three times in a
        row while writing nothing; the read-back held the path of the registry of the driver. It
        is deleted. `Set-PrintConfiguration` is the way, and the write has to be read back.
     3. **The job number must continue where the folder was left.** A rename on Windows
        overwrites, so a document of one run was destroyed by the next.
   - **M2** (the duplex per job) and **M4** (the paper and colour agreement) need the server, so
     they are proven in S07 and S03. **M5** (the printer surviving a reboot and a driver
     uninstall) needs the service, so it is proven there.
4. BL-004 (S03) stays `PROPOSED` until the human approves it. The S02b gate now passes, so the
   only thing that holds it back is the approval.

## Easily missed context

- This project is **fresh**. `../rustility-printer` is an abandoned, different design — do not read it
  as a reference implementation and do not copy from it (`handoff/DECISIONS.md` D-002).
- The BLUEPRINT open decisions are **answered** (2026-12-16): D1 Rust, D2 Apache-2.0,
  D3 ports 47631/47632/47633 (never 631), D4 the server is a tray app with autostart in v1.
  See `docs/DECISIONS.md`.
- The repo is **local only** for now; the human decided not to push to GitHub yet.
- The dev machine is **Linux**. Windows-only code must compile for `x86_64-pc-windows-msvc`:
  `cargo check --workspace --target x86_64-pc-windows-msvc`. The step is then marked
  "WAITING FOR MANUAL TEST" and the human runs it on Windows. The target is installed here, so
  the command runs as part of the verification.
- The IPP codec in `crates/rusty-ipp` is **pure** (no I/O, no async). The document data comes back
  from the parser as a separate `rest` slice, so the parser never copies a whole document. A
  caller that re-encodes must put `rest` back into `data` (see `tests/golden.rs`).
- The codec has **hard limits** in `crates/rusty-ipp/src/limits.rs`. Raise them there, never in
  the parser.
- The human owns every Windows measurement. Never guess a Windows result; write `UNVERIFIED`.
- **`Microsoft IPP Class Driver` needs the IPP port monitor.** The driver (`ippclass.dll`)
  renders and translates, but the sending is done by `ippmon.dll`, and the port must be a
  port of that monitor (the name of an Internet Port is the url of the printer). A Standard
  TCP/IP port with that driver shows a printer in the list and throws every job away
  without a word. Run 6 was exactly that mistake.
- **A feature can say "Enabled" while its payload is broken.** On the machine of run 6,
  `Printing-Foundation-InternetPrinting-Client` was Enabled while `ippmon.dll` was not on
  the disk. Check the file, not the state of the feature.
- **"Windows talked to the listener" is not "a job can be sent".** That mistake cost six runs.
  The proof that matters is a `Print-Job` (0x0002) whose user agent is not `WindowsPowerShell`.
- **Plan C needs no optional Windows feature**, so it survives a Windows update that removes the
  Internet Printing Client. Its duplex answer costs nothing on the server, because §5.1 and §5.4
  already carry `sides` and the SumatraPDF `duplex` mapping. The price is the file overwrite race
  (must-fix M1) and the paper/colour that is baked into the client PDF (must-fix M4).
- **The print options travel next to the document, not inside it.** `X-Options` in §5.1, the
  server is the supervisor and returns `X-Applied-Options` (M7), the client service locks the
  DEVMODE of the printer it installed (M8), and `X-Options` is validated strictly (M9).
- **Port 47633 changed meaning.** The client loopback IPP port is gone; 47633 is now the client
  control API. The IPP codec (`crates/rusty-ipp`, 33 tests) is **parked**, not deleted.
- **One client printer per profile, with its own folder and its own file port**
  (`<spool>\<profile_id>\out.pdf`). The user picks the destination by picking the printer. Two
  profiles never share a file; only two jobs for the same profile collide.
- **The report of the spike is written as the run goes on.** The first package left an empty
  result folder, because the report was written on the last line only. Never do that again: a
  spike that dies halfway still has to say what it saw.
- **The watcher is written and green** (`crates/rusty-client/src/spool.rs`). Two signals decide a
  file is complete: the writer let go of the handle (a sharing violation on an exclusive open,
  Windows only) and the size stopped changing. The document is **moved**, never copied. Proven on
  Linux: three documents in a row intact, two profiles at once. The Windows package is
  `~/azalea-projects/s02b-spike.zip`.
- The S02 spike advertises one format by default (`application/pdf`). `--formats a,b` changes the
  advertised `document-format-supported`; the **first** format is the default. A `Print-Job` that
  names no format uses that default. A format that is not advertised is refused with 0x0408 and
  is **not** saved.
- The spike listener is a **binary**, not a library. Its test `crates/rusty-client/tests/spike.rs`
  starts it as a process on a free port and talks raw HTTP/1.1 to it, so the test needs no HTTP
  dependency.
- `rusty-client` now depends on `axum` 0.8.9 and `tokio` 1.53.4 (BLUEPRINT §4). The spike uses
  axum's `Method`/`Uri` extractors, not the `:method`/`:path` pseudo-headers: those only exist in
  HTTP/2 and always read as `<unknown>` over HTTP/1.1.
- **Pass the arguments of a PowerShell script in a hashtable, never in an array.** An array
  splat (`@args`) does not bind `-Port` to the parameter `Port`; PowerShell reads the text
  `"-Port"` as the value and fails. The symptom is silent: the script never runs and only its
  error is left. A hashtable splat (`@{ Port = $Port }`) binds by name.
- **A Standard TCP/IP port with the *Microsoft IPP Class Driver* DOES carry IPP.** This is the
  finding of run 3, and it overrules what runs 1 and 2 said. The port reads as `RAW` in
  `Get-PrinterPort`, but the driver speaks HTTP over the socket: the run 3 log holds a
  `Get-Printer-Attributes` (0x000b) request from Windows itself, with the user agent
  `Internet Print Provider`, over exactly that port. **No *Internet Printing Client* feature
  and no Internet Port are needed** — the machine of run 3 had no `ippmon.dll` and it worked.
  The check in `run-spike.ps1` therefore is "does the port carry IPP", not "is the monitor
  `Internet Port`".
- **Windows sends IPP 2.0 first and falls back to 1.1.** The codec has to accept both, and the
  answer has to carry the version of the request. The wire format of 2.0 (PWG 5100.11) is the
  same as 1.1, so it is a version check and not a second parser.
- **The details of a printer port are in the registry, not in `Get-PrinterPort`.** In
  PowerShell 5.1 that cmdlet leaves `PortNumber`, `Protocol` and `PrinterHostAddress` **empty**,
  whichever way it is called. The values are in
  `HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports\<name>`: `HostAddress`, `Port`,
  `Protocol`, `PortMonitor`. Every check of a port has to read them from there.
- **A port stays in the registry after `Remove-PrinterPort`.** The spooler keeps it in
  `HKLM:\SYSTEM\CurrentControlSet\Control\Print\Ports`, and a port that is still in the
  registry makes `Add-PrinterPort` say "The specified port already exists".
- **One wrong value syntax makes Windows refuse the whole answer.** `printer-state-reasons` and
  `job-state-reasons` are **enums** (RFC 8011 §5.4, §5.3), not keywords. When the answer was
  refused, Windows retried the same request four times and then stopped — that is the symptom
  of a malformed answer, not of a printer that is not there.
- **The human runs one command.** `tools/spike/run-spike.cmd` does the whole spike and leaves a
  `result.zip` next to itself. The human only sends that zip back. The PowerShell scripts were
  checked with pwsh on Linux, which is how the four defects listed in the CHANGELOG were found.
- **The human does not need Rust on Windows.** The spike is built here for
  `x86_64-pc-windows-gnu` and shipped as a zip:
  `cargo build -p rusty-client --bin spike --target x86_64-pc-windows-gnu --release`, then pack
  the exe with `tools/spike/*.ps1` and `tools/spike/README-WINDOWS.md`. The zip goes to
  `/home/ubuntu/azalea-projects/s02-spike.zip`. Rebuild it whenever the spike changes.
- Test printer for every print test on the server: **Microsoft Print to PDF** (no paper needed).

## Blocked / questions for user

- S02 needs the human to run the package on Windows 10 and Windows 11 and send back
  `result.zip`. Until then the questions of `docs/SPIKE-RESULTS.md` that are still open stay
  unanswered, and no Windows result may be written down.
- D-007 is signed off, so BLUEPRINT.md is already rewritten. **S02b passed on 2026-12-17**, on
  Windows 10 and Windows 11. What is still missing is the
  Plan C spike has to run on Windows 10 and Windows 11 before S03 starts.

## Anomalies

- The commit hash was written into the header of this file before, and four commits existed only to
  refresh it (`docs(handoff): record the S02 run N commit hash`). A commit cannot contain its own
  hash, so that hash was always stale by one commit. The header now points at `git log -1` instead.
  Those four commits are history and are not rewritten.

- none (other than the commit-hash line above)

## Recent handoffs (last 5)

| Time | From | To | Note |
|---|---|---|---|
| 2026-12-16 16:30 | Hermes Agent | Hermes Agent | S02 run 3 read: the TCP port with the IPP driver works, IPP 2.0 and a malformed answer were the blockers; run 4 waits for the human |
| 2026-12-16 15:40 | Hermes Agent | Hermes Agent | S02 tooling done: the spike, 6 scripts, the results sheet; 41 tests green |
| 2026-12-16 14:10 | Hermes Agent | Hermes Agent | S01 done: the IPP codec, 33 tests green |
| 2026-12-16 13:30 | (start) | Hermes Agent | Repo created, S00 scaffold + handoff structure written |
