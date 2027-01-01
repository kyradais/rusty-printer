# HANDOFF

> Live file. Always reflects the CURRENT state. History lives in CHANGELOG.md.

- Last updated: 2027-01-01 by Copilot SDK
- Branch: `main` | Last commit: see `git log -1`
- Build/test state: `cargo test --workspace`, `cargo fmt --all -- --check`, and `node --check` for both dashboard scripts pass. A Node behavior harness confirms theme persistence/reload, invalid-value fallback, accessible control state, and storage-error feedback in both UIs. Server Clippy is blocked by existing `clone_on_copy`/`too_many_arguments` lints in `admin_api.rs` and `api.rs`. Windows GNU/MSVC cross-checks are unavailable because their targets are not installed; browser visual and Windows Service/tray/print tests remain pending.

## In progress

**Latest GitHub release: v0.4.0.** Commits `3d5d081` (Server Service/tray separation),
`61ad062` (dashboard themes), and `a0bb60a` (release preparation) are pushed to `main`.
Windows GNU release binaries and both ZIP packages were built and verified; the uploaded assets
were downloaded again and match their SHA-256 hashes. Release:
https://github.com/kyradais/rusty-printer/releases/tag/v0.4.0
Windows 10/11 Service, tray, printer, and browser visual checks remain pending. Previously
noted unrelated Client/server formatting edits remain untouched and excluded.

**BL-019 (Dashboard light/dark themes) is implemented and waiting for browser visual verification.**
Both dashboards now have an accessible theme switch with per-origin browser `localStorage`
persistence, invalid-value fallback to dark, and visible storage-error feedback. Node syntax and
behavior checks, `cargo test --workspace`, and `cargo fmt --all -- --check` pass. No server/API
preference or dependency was added. Manually check the light/dark appearance and persistence
after reload in each browser origin. S11b/BL-017 remains separately in progress and waiting for
real Windows Service and printer validation; this task does not start S11c.

**S11b (BL-017 stage 1 — Server Windows Service and separate interactive tray) is implemented but not verified on Windows.**
The Server now has Service Control Manager commands, automatic startup registration, a
service-backed API/queue/print process, and a separate user-session tray/dashboard. Service
installation selects the existing preferred/user database directory and passes it to the
service; `--data-dir` is available for custom locations. Tray Exit requests service shutdown.
The service remains `START_PENDING` (with checkpoints) until the API listener is bound, then
reports `RUNNING`; shutdown reports `STOP_PENDING` and finally `STOPPED`. Workspace tests and
targeted format checks pass. Strict Clippy remains blocked by existing crate lints; Windows GNU
and MSVC cross-checks are unavailable because their targets are not installed. Boot-before-login
printing, service access to the existing data directory and installed printer, and post-login
tray behavior still need real Windows 10/11 verification. Stage 2 (S11c) must not start until
S11b is verified and explicitly requested. Themes remain deferred to proposed BL-019.

## Anomalies

When resuming this task, these Client source and test files were already modified in the
worktree: `crates/rusty-client/src/{commands_s07.rs,config.rs,control_api.rs,main.rs,print_watcher.rs,windows_service.rs}`
and `crates/rusty-client/tests/{control_api.rs,e2e_s06.rs,print_watcher.rs}`. They are outside
S11b and were left untouched.
`crates/rusty-server/src/api.rs` also had formatting-only changes outside S11b's Write list and
was left untouched.

**S10c (BL-018 — Windows tray menu event dispatch) is implemented and waiting for manual testing.**
The shared tray thread now pumps the Win32 message queue for the hidden `tray-icon` window and
installs the initial context menu at icon creation. This fixes the common code path for Client
and Server. Workspace tests, Windows GNU release build, package verification, and tray-specific
Windows Clippy pass. Right-click and Dashboard/profile/Exit actions still need to be tested on
Windows 10/11.

**S10b (BL-016 — client-managed print Properties) is implemented and waiting for manual testing.**
Per-profile print defaults persist on the client and are used by both the dashboard watcher and
Windows Service. The tray profile and dashboard printer card open the in-app editor; Windows
printer Properties remains a separate fallback. All/odd/even selection is handled by the
server and SumatraPDF path. Linux tests and the Windows GNU cross-check pass. Manual UI and
print verification on Windows 10/11 is still required.

**S11a (BL-015 — console-free GUI launchers and portable packages) is also waiting for manual testing.**
The two GUI-subsystem binaries launch the existing server/client desktop binaries with
`CREATE_NO_WINDOW` and redirect output to the app log. The console CLI binaries and the
client Windows Service remain unchanged. The portable ZIP builder includes both GUI launchers
and their companion binaries. Launch/close behavior still needs real Windows 10/11 runs.
S11 installer/autostart is still a later step.

The human asked to make tray Exit semantics explicit in the feature list. This is stated in
`handoff/SCOPE.md` and the BL-010/BL-011 titles: server Exit stops the running server service;
client Exit stops the client application. Closing the dashboard is not Exit.

BL-016/S10b is now approved and in progress. Human decision: persist managed defaults per
installed client profile, retain Windows printer Properties separately as a fallback, and
verify advanced options before exposing them. The current SumatraPDF CLI supports odd/even
page selection; quality is not exposed by that backend. Implementation must update both the
dashboard watcher and Windows Service so saved properties apply to every job.

The human requested Settings for both applications. BL-017 records `PROPOSED` dashboard settings
for Windows autostart and a light/dark theme persisted in browser `localStorage`. The relationship
between client tray autostart and Windows Service startup, plus any additional settings, remains
open for a later decision.

GitHub Release v0.3.0 is published with both validated Windows GNU ZIP packages:
- `/home/ubuntu/azalea-projects/rusty-printer-server.zip` (14,021,494 bytes), SHA-256
  `e56250427473f4cca8123d285108f7ea169afef5922c25770f1eac38335b04ea`.
- `/home/ubuntu/azalea-projects/rusty-printer-client.zip` (2,315,125 bytes), SHA-256
  `7d0da883c18686ee7c36f6ed3fd1bee52f5e16bcd0ac2621e36609f07dfd1909`.
- Release URL: `https://github.com/kyradais/rusty-printer/releases/tag/v0.3.0`.
- Both uploaded assets were downloaded again and matched their local SHA-256 checksums.

The earlier S07, S09 and S10 implementations are present. Their detailed notes below are
historical handoff evidence; BL-016 and BL-015 are the current items awaiting Windows testing.

- `crates/rusty-client/src/{spool_watcher,service,uploader,installer,installed,windows_service,commands_s07}.rs`.
- The command line of BLUEPRINT §5.6: `install-profile <server> <profile> --name "..."`,
  `remove-profile <server> <profile>`, and `service install | uninstall | status | run`.
- The Windows service is registered with the API of Windows (`windows-sys`, only for
  `cfg(windows)`), and not with `sc.exe`. The reason is in `docs/DECISIONS.md` D-008.
- The rules of §5.6 are checked in the code, including that the printers of the user are never
  touched: the removal takes the port away by the exact path that was written down when it was
  made.
- **Proven by 8 end-to-end tests** in `crates/rusty-client/tests/e2e_s07.rs` against a real
  server of the product.
- **Still open:** the printer in *Devices and Printers*, a print from Word and from a browser
  on Win10 and Win11, two profiles at the same time, the service that starts by itself after a
  restart, and the removal that leaves the printers of the user alone.

**S06 (BL-007 — the client core: discover, pair, upload) is DONE and proven on two real
Windows machines over a real network.**

The acceptance package of S07 is at `/home/ubuntu/azalea-projects/s07-two-pc.zip`
(4533285 bytes, sha256 `4c1f5d39c4cd3af8971ccd2ade598d980a6adf1b5231047f8d49b93b43d2aa02`.
The sha256 changes with every build, because the zip keeps the time of the files. The package
is made again with `tools/s07/two-pc/make-package.sh`).
It has `PC1-SERVER` (the server, the tool of the command line, the printer of the test) and
`PC2-CLIENT` (the client, the installer of the printer, the service, the print test). Both
scripts are parsed clean with PowerShell 7.4.6, and they run on the PowerShell 5.1 of
Windows.

There is a second way to run PC2: `pc2-manual.cmd`. The print is done by the person. The
window of PC2 shows the name of the printer in big letters and waits, and the person prints
from a browser or from Word with that printer. The name of the application that made the
print is read out of the document itself, out of the `/Producer` and the `/Creator` of the
PDF. This is the way to prove the item of the acceptance that asks for a print from a
browser and from Word.

On PC2 the run is done **three turns in a row** by `pc2-repeat.cmd`. It asks for the PIN
once, keeps the file of the configuration of the client after the first turn, takes the log
of the service away at the start of every turn, and writes the result of every turn in a
folder of its own (`result/run-01`, `result/run-02`, `result/run-03`). The summary is in
`result/summary.txt`, and it says for every turn whether it passed and which checks did not
pass.

The check of the syntax is `tools/check-ps-syntax.ps1` and the check of the variables is
`tools/check-ps-variables.ps1`; both run with `pwsh` 7.4.6 on the build machine.

- `crates/rusty-client/src/{discovery,pairing,api_client,config}.rs` and `main.rs`, plus
  `crates/rusty-server/src/discovery.rs` for the answer of the server.
- The command line is `rusty-client cli <command>`: `discover`, `pair`, `servers`, `profiles`,
  `send`, `job`, `cancel`.
- **Proven by 10 integration tests** against the real server with the real HTTPS: the pairing
  pins the fingerprint of the certificate, a wrong PIN does not pair, a server with another
  certificate is refused, a document goes in and gets a place in the line, the profiles and the
  state of a job come back, a job can be canceled, `401` and `415` fail the way they should,
  and the client finds the server on the network.
- **The whole loop by hand:** the server on the machine, `discover` finds it, `pair` pairs and
  pins the fingerprint, `send` sends the document, and the job goes `queued` and then `done`.
- **The run over two machines PASSED.** It was done on two real Windows machines over a real
  network: the pairing, the pinning of the certificate, the profiles, the refusals, the
  sending, the print and the state of the job all work. The print really came out on PC1:
  `printed.pdf`, 601628 bytes, `%PDF-1.7`, `Microsoft: Print To PDF`.
  The discovery did not find anything, because the address of PC1 is a public address of a
  tunnel and the two machines are not in the same network. A broadcast does not cross that,
  so it is not a bug. The third run tried the discovery again at the address of the server,
  with the datagram going to that one server and not as a broadcast, and it found nothing
  either, because the port of UDP 47632 is closed on the way out of the network.
  **The checklist of what has been reached is `docs/CHECKLIST.md`.**
  The package for the run is
  `/home/ubuntu/azalea-projects/s06-two-pc.zip` (4384471 bytes, sha256
  `7e3121c18bca2aa23560b366bc9dac0f0d3b541748e3f6e3c7e31088c166c40d`), with the two machines
  in two folders: `PC1-SERVER\` and `PC2-CLIENT\`. It is built by
  `tools/s06/two-pc/make-package.sh`.
- **The run on a real Windows PASSED.** The first run (Windows 10 build 19045) found two
  faults, both fixed: the cancel of a job got a `409` because the worker had taken the job
  already, and the script threw at the end on an empty file of the error. The second run was
  all green: the print came out (603362 bytes, `%PDF`, *Microsoft: Print To PDF*, 2 pages of
  A4), the cancel worked, and the server whose certificate is not the one that is pinned was
  refused. **S06 is DONE.**

**BL-006 (S05 — the jobs of the server, the queue and the workers) is DONE, and the run on
a real Windows PASSED** (Windows 10.0.19045, the fourth run of the package, 2026-12-17).

- `queue.rs` (one line per profile, the spool, the wait between two tries, the cleaning of the
  old documents), `worker.rs` (one worker per profile, one job at a time), the three job routes
  in `api.rs`, the table of the jobs in `db.rs`, and `JobAccepted`/`JobStatus` in `rusty-proto`.
- **Proven by a real run with `curl` over HTTPS:** a job was accepted with
  `{"job_id":1,"position":1}` and the header `X-Applied-Options`; three jobs to one profile came
  out `done` in the order they came in; a profile that was added while the server was running
  got its worker within five seconds; a printer that is not there left the job `queued` with a
  growing wait; the server was killed and started again and the waiting jobs were still there; a
  waiting job was cancelled; a job of another client was `403`; a body that is not a PDF was
  `415`; an option that is not known was `400`.
- 14 integration tests in `crates/rusty-server/tests/api_s05.rs`.
- **The run on a real Windows PASSED.** The PDF came out of the *Microsoft Print To PDF*
  printer with 602723 bytes and `%PDF` at the start, and `pdfinfo` says that it has 2 pages of
  A4, which is the two copies of one page. The two jobs came out in the order they came in;
  the printer that is not there kept its job in the line and it could be cancelled; the
  certificate was kept over the restart and the job of before the restart was still there; a
  client that is not the owner of a job got `403`; and `415`, `400` and `401` all failed the
  way they should. The report of the run says `the result is: PASSED`.
- The package of that run:
  `/home/ubuntu/azalea-projects/s05-print.zip` (3245837 bytes, sha256
  `afbaf57c3814afcd2acf3f8c89e8dcefaa11c5f53d1702f70bf9eab5bbe09a7d`), with `run-s05.cmd` for
  the automatic run and `README-WINDOWS.md` for the manual one. The commit of the package is
  `d6cb135`, and it is built by `tools/s05/make-package.sh`.
- **Still open: a CI that runs the package on Windows.** The four faults of the runs on
  Windows would have been found there, and not by the hand of a person.
- **The third run on Windows got as far as the print.** The PDF came out (602723 bytes), the
  two jobs came out in the order they came in, the certificate was kept over the restart,
  and `415`, `400` and `401` all failed the way they should. The one fault was in the test:
  after the restart it read the job of before the restart with the token of a new client,
  and the server said `403`, which is the right answer, because a job belongs to the client
  that sent it. The job was never gone: the token of the owner still reads it with `200`.
- **The second run on Windows stopped at the first job.** The pairing worked, and the JSON
  of the options came to the server without its marks: Windows PowerShell 5.1 takes the marks
  out of an argument of a program of the machine. The headers go into a file now
  (`-H "@file"`), and the body of the pairing too.
- **The first run on Windows stopped at the first call to the API.** Everything before it
  worked. The transport of the client is `curl.exe` now, and not `System.Net.Http`, because
  the .NET Framework of the machine takes the proxy of the machine and fails on `127.0.0.1`.
  The trust of the certificate of the server is still the pinning: the certificate of the
  server is the only one that is trusted (`--cacert`).

**BL-005 (S04 — the core of the server) is DONE in the code and proven on Linux.** The run on
a real Windows is still open, and only two things need it: the folder of the data
(`%ProgramData%\rusty-printer`) and the certificate of the server on a real machine.

- `config.rs`, `db.rs` (SQLite, built into the program, WAL), `tls.rs` (the certificate of the
  server and its fingerprint), `auth.rs` (Argon2id for the PIN, the tokens, the book of the
  wrong PINs), `api.rs`, `server.rs` and `main.rs` (the command line) are written.
- **Proven by a real run with `curl` over HTTPS:** `GET /info` 200 · `POST /pair` with a wrong
  PIN 401 · with the right PIN 201 and a token · `GET /profiles` with the token 200 · without
  the token 401 · a token that was taken away 401 · six wrong PINs from one address gave
  `401 401 401 401 429 429`, and the right PIN while it was locked out was still 429.
- 10 integration tests in `crates/rusty-server/tests/api_s04.rs`. They run everywhere, because
  they do not need the print system and they do not need a network.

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

### The printers of the machine are asked, not guessed

The last Windows run failed for two reasons, and they are apart from each other.

**SumatraPDF was not there.** The package never carries SumatraPDF, because it is GPLv3 and
this project is Apache-2.0. The run of before had the file next to the exe, and the fresh
copy of the package did not, so the print could not start. Now:

- the test fetches SumatraPDF from the site of the author itself and checks the sha256 of the
  file (`719f689b34f47be8ca105ce8484948474dafde0e106bab599e4a89326070c3d0`) before it uses it,
  so a fresh copy of the package works without any step;
- the server looks for SumatraPDF next to **its own program**, and not only on the path of the
  system, because a program that is installed in a folder is meant to find its helper there.

**Every printer had no papers and no duplex**, even the three EPSON printers that really have
a duplex. The reading was wrong in two places:

- `Win32_Printer.PaperSizes` is empty on most machines. The property that has the papers is
  `PaperSizeSupported`, a list of the `DMPAPER_*` numbers.
- The DEVMODE says what the setting of the printer is **now**, not what the printer can
  **do**. For the capabilities the call that answers it is `DeviceCapabilities`: `DC_PAPERS`
  (2) gives the papers the printer has, `DC_DUPLEX` (7) says whether it can print on both
  sides.

The lister asks the printer itself now, for every printer. The answer of WMI is still used for
the duplex and for the state of the printer, because WMI knows the printer that is on a
network and knows whether the printer is offline.

`tools/s03/diagnose-printers.cmd` only reads, and writes `printer-info.txt` in the result
folder: the printers from `Get-Printer`, `Get-PrintConfiguration`, `Win32_Printer` and the
print system itself. Use it before guessing again.

**The Windows run of the package passed.** SumatraPDF left with the code 0, the PDF came out
whole with 603063 bytes and `%PDF-1.7`, and two copies of one page made two pages.

**The run PASSED, and S03 is done.** The list of the printers works: all ten printers of the
machine are there, and every one of them has its papers, taken from the names that the driver
uses. `abilities_error` is `null` for every one of them and `counts_agree` is `true` for every
one of them, so SumatraPDF will not give up on any of them. The print works: SumatraPDF left
with the code 0, the PDF came out whole with 603063 bytes and `%PDF-1.7`, and `pdfinfo` says it
has two pages and that the page is A4 (595.32 x 841.92 points). Two copies of one page made
two pages.

The duplex is still not proven, and the software cannot prove it: every printer of the machine
answers 0 for the duplex, and the `Fax` answers -1. What that says is that the driver reports
one way of printing. Whether the printer can print on both sides on its own is a fact about
the printer, and not about the driver, and it is not known here. The server never sends a
duplex that the driver does not report, and a job that asks for one is printed on one side
with a note about it.

**The run of the package failed before it did anything.** The variable `$outDir` was used on
line 128 of `run-s03.ps1` and was never given a value; the name of the folder of the result
in that script is `$ResultFolder`. It was a fault of ours, and it cost a run of the human.

The parser of the scripts was not enough for that, because a script that parses can still use
a variable that was never given a value. So there is a second check now:
`tools/check-ps-variables.ps1`. It walks the tree of the script with the parser of
PowerShell, so it knows the order of the lines, and it says every variable that is used
before it is given a value. It found nothing else in the scripts of the project, and it was
tested against the fault itself: a script with `$outDir` in it is caught, and the line is
named. The check is in the CI.

**The run of the new package failed at the very first step: the process died without a
word.** The error was empty and the exit code was not zero, and that is the shape of a
process that died, and not of a script that failed. The reason was the buffer of the sizes of
the papers: the print system writes a `POINT` per paper, and a `POINT` is two `LONG`, so
every paper takes eight bytes and not four. The buffer was four bytes per paper, the print
system overran it, and the process was killed. The buffer is eight bytes per paper now, and
the numbers are read as two `Int32`.

Two things were done so that this cannot be silent again: the exit code is written down when
the script dies without saying anything, and the error of the program and its answer are kept
apart in the test script, because they were mixed with `2>&1` and the error line came in the
way of the JSON.

**The diagnostic measured every printer of the machine**, and the counts of the papers, the
names and the sizes are the same for all of them, so SumatraPDF will not give up on any of
them: `EPSON L3210 Series` 28, `EPSON L360 Series` 22, `EPSON L3210 Series` (network) 28,
`Microsoft Print to PDF` 10, `Microsoft XPS Document Writer` 107, `Fax` 69,
`OneNote (Desktop)` 10, `OneNote for Windows 10` 2, `rusty-printer kasir` 10,
`rusty-printer struk` 10.

**The duplex is 0 for every printer**, and the `Fax` answers -1, which is the sign that the
print system could not answer. Whether a printer can print on both sides on its own is not
answered by the driver, and it has to be answered by a test on the printer itself, with paper
and a pair of hands.

**The papers are there now.** Every one of the ten printers of the machine has them, and
`abilities_error` is `null` for all of them, so the print system answered every time. The
real printers say A4, A6, A5, Letter, Legal, A3, A2.

**The duplex is still `no` for every printer, and it is not measured yet.** The diagnostic
only looked at one printer, and that one is the *Microsoft Print To PDF*, which cannot print
on both sides. The diagnostic now measures every printer.

**Three things were read out of the source of SumatraPDF 3.6.1.** SumatraPDF gives up on a
printer when `DC_PAPERS`, `DC_PAPERNAMES` and `DC_PAPERSIZE` do not have the same count, and
prints nothing without saying anything. So the counts are read here too, the printer has the
field `counts_agree`, and the server refuses the job with the reason instead of losing it.
The names of the papers come from `DC_PAPERNAMES`, because those are the names that
SumatraPDF matches exactly. And `DC_PAPERSIZE` is 3, and not 17.

**The list of the printers still said no papers and no duplex for every printer.** The report
of `diagnose-printers.ps1` says what is really there:

- `DeviceCapabilities` works. The printer `rusty-printer kasir` has ten papers, the numbers
  are `1, 3, 5, 6, 7, 8, 9, 11, 12, 13`, and the duplex is 0, which is right because it is
  the *Microsoft Print To PDF*.
- `Get-PrintConfiguration` works too, and says `PaperSize = A4` and `DuplexingMode =
  OneSided`. But that is the **setting of the printer now**, and not what the printer can do.
  A printer that is set to one side can still print on both sides.
- The property is called `DuplexingMode`, and not `Duplexing`. The old code asked for
  `Duplexing`, which is not there, so it always got nothing.

So three things were changed: the script is written to a file and run with `-File`, and not
given with `-Command`; the abilities of the printer are the only answer that counts now, and
the configuration of the printer is the fallback; and the reason is written down when nobody
answers, in the field `abilities_error`.

**Two wrong numbers were found in the code by reading the source of SumatraPDF, and the
documentation of Windows.** Both are fixed now:

- `DC_DUPLEX` is **7**, not 6. The number 6 is `DC_BINS`, the number of the paper trays, so
  the old code was asking the printer for its trays and reading the answer as its duplex.
- SumatraPDF matches the **name** of a paper against the names that the driver of the
  printer uses, and takes it only when it is exactly the name of the driver. A driver that
  calls the A4 "A4 210 x 297 mm" makes `paper=A4` be ignored, and the paper of the printer
  wins. The number of the paper in the `DMPAPER_*` list is the same everywhere, so the
  server now sends `paperkind=9` as well, **after** the name, because SumatraPDF reads the
  list from left to right and the last one wins.

The token `ignore-pdf-print-settings` is not sent: it belongs to SumatraPDF 3.7, and the
program that is used is 3.6.1.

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
4. **BL-004 (S03 — the print backend) is DONE.** The backend prints through SumatraPDF on a real
   Windows machine, and the PDF comes out whole. **The duplex on a real printer is still open**,
   and it belongs to S07, where the duplex of a job comes from the client.
   - The package `/home/ubuntu/azalea-projects/s03-print.zip` carries the scripts and
     `rusty-cli.exe`. **It never carries SumatraPDF**, because SumatraPDF is GPLv3 and this
     project is Apache-2.0. The test fetches it itself and checks the hash of the file.
5. **The next step is BL-005 (S04 — the server core): config, DB, TLS, pairing.** Nothing before
   it can be finished without it: M7 (`X-Applied-Options`), M9 (the validation of `X-Options`)
   and the pairing of the client all live there.
   - Before that, one more Windows run is worth it: `diagnose-printers.cmd` only reads, and it
     says what the machine really knows about its printers. If the papers and the duplex are
     still empty after the change to `DeviceCapabilities`, the answer is in that file and not
     in a guess.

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
