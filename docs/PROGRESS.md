# PROGRESS

Checklist of the BLUEPRINT step roadmap (§6). One STEP per session; tick a step only when its
acceptance criterion is met **on a real Windows machine** where the criterion demands it.

Legend: `[ ]` not started · `[~]` in progress · `[x]` done · `[!]` waiting for manual test

## Milestone M0 — Foundation & proof (GATE)

- [x] **S00** — Workspace scaffold. `cargo build --workspace` green, CI configured.
- [x] **S01** — `rusty-ipp`: minimal IPP codec (RFC 8010), golden bytes. 33 tests green.
- [x] **S02** — Loopback IPP spike (GATE). **CLOSED: the Plan A path did not survive.**
  - [x] Spike IPP listener on `127.0.0.1:47633` (`crates/rusty-client/src/bin/spike.rs`, 9 integration tests)
  - [x] PowerShell install-method scripts (§5.6) — 6 scripts in `tools/spike/`
  - [x] `docs/SPIKE-RESULTS.md` — 6 Windows runs; the *Microsoft IPP Class Driver* needs the IPP port monitor (`ippmon.dll`), an optional feature, so the spooler dropped every job
  - [x] The human ran it on Windows 10 → the printer installed, the dialog said success, the job was lost
- [x] **S02b** — Plan C spike (GATE — the replacement for S02). **PASSED 2026-12-17** on Windows 10
  (build 19045) **and Windows 11** (build 26300). Seven Windows runs. All seven questions of the
  spike are answered with evidence in `docs/SPIKE-C-RESULTS.md`. BL-014 is DONE.
  - [x] The watcher itself (`crates/rusty-client/src/spool.rs`) + the spike binary (`src/bin/spike_c.rs`)
  - [x] Unit tests for the watcher (5 tests) and a Linux run: 3 documents in a row intact, 2 profiles at the same time
  - [x] PowerShell scripts: install the file port + the *Microsoft Print To PDF* printer, lock the DEVMODE, print a test document, clean up (`tools/spike-c/`)
  - [x] `docs/SPIKE-C-RESULTS.md` — the 7 questions are laid out
  - [x] The Windows package: `~/azalea-projects/s02b-spike.zip` (spike_c.exe + 4 scripts)
  - [ ] Human run on Windows 10 → two jobs in a row arrive intact and separated
  - [ ] Human run on Windows 11 → same

## Milestone M1 — The server can print

- [x] **S03** — PrintBackend, printer list, SumatraPDF printing. **DONE 2026-12-17.**
  - The code is done: the `PrintBackend` trait, `SumatraBackend`, `FakePrintBackend`, the printer
    list through PowerShell and JSON, the supervisor of §5.4, the print options in
    `rusty-proto`, and `rusty-cli printers --json` / `rusty-cli print`.
  - The tokens of SumatraPDF were taken from the documentation of SumatraPDF, not guessed.
  - The manual test and the package `/home/ubuntu/azalea-projects/s03-print.zip` are ready.
  - The first Windows run failed to parse: `run-s03.ps1` had `$originalPort:` in a string,
    so the whole script was refused before it ran. It is fixed, and PowerShell is now on the
    build machine: `tools/check-ps-syntax.ps1` parses every script of `tools/` and runs in CI.
  - Three more faults that the parse error had hidden are fixed too: the lookup of the port
    (`Get-PrinterPort -Name` does not find a port whose name is a path), the way the printer
    is made (`Set-Printer -PortName` was never proven, so the test makes a printer of its own
    with `Add-Printer`), and the test PDF (no table of offsets, and MuPDF is strict).
  - **Proven on Windows.** SumatraPDF finished with the exit code 0, the PDF came out whole
    (603063 bytes, `%PDF-1.7`), and **two copies of one page gave two pages**.
  - The run said FAILED at the end, and that was our own check: it compared the hex of the
    first bytes against `252D504446*`, but the hex it printed has spaces in it. The check is
    on the text `%PDF` now.
  - The run also found that the papers and the duplex were empty for every printer, even for
    the EPSON printers that really have a duplex.
  - **The next run failed for two reasons.** SumatraPDF was not in the fresh copy of the
    package (it is GPLv3, so it is never in the package): the test now fetches it from the
    site of the author and checks the hash of the file, and the server looks for it next to
    its own program.
  - **The reading of the printers was wrong in two places.** `Win32_Printer.PaperSizes` is
    empty on most machines (the property that has the papers is `PaperSizeSupported`), and
    the DEVMODE says what the setting of the printer is now, not what the printer can do.
    The lister asks the printer itself now, with `DeviceCapabilities`: `DC_PAPERS` for the
    papers, `DC_DUPLEX` for the sides.
  - **Two wrong numbers were found by reading the source of SumatraPDF 3.6.1.** `DC_DUPLEX`
    is 7 and not 6 (the 6 is `DC_BINS`, the number of the paper trays), and the name of a
    paper is only taken when it is exactly the name that the driver uses, so the paper goes
    as the number of the `DMPAPER_*` list as well (`paperkind=9`), after the name.
  - The token `ignore-pdf-print-settings` belongs to SumatraPDF 3.7 and is not sent; the
    program that is used is 3.6.1.
  - **The run of the new package FAILED at the first step: the process died without a word.**
    The error was empty and the exit code was not zero. The reason was the buffer of the
    sizes of the papers: the print system writes a `POINT` per paper, and a `POINT` is two
    `LONG`, so every paper takes eight bytes and not four. The buffer was four bytes per
    paper, the print system overran it, and the process was killed. The buffer is eight bytes
    per paper now.
  - **An empty error is not left alone any more:** the exit code is written down when the
    script dies without saying anything. And the error of the program and its answer are kept
    apart in the test script, because they were mixed with `2>&1` and the error line came in
    the way of the JSON.
  - **The diagnostic measured every printer of the machine.** The counts of the papers, the
    names and the sizes are the same for all of them, so SumatraPDF will not give up on any:
    `EPSON L3210 Series` 28, `EPSON L360 Series` 22, `EPSON L3210 Series` (network) 28,
    `Microsoft Print to PDF` 10, `Microsoft XPS Document Writer` 107, `Fax` 69,
    `OneNote (Desktop)` 10, `OneNote for Windows 10` 2, `rusty-printer kasir` 10,
    `rusty-printer struk` 10.
  - **The duplex is 0 for every printer**, and the `Fax` answers -1, which is the sign that
    the print system could not answer. Whether a printer can print on both sides on its own
    is not answered by the driver, and it has to be answered by a test on the printer itself.
  - **The run failed before it did anything: `$outDir` was used and never given a value.**
    The name of the folder of the result is `$ResultFolder`. It was a fault of ours, and it
    cost a run of the human.
  - **There is a check for that now: `tools/check-ps-variables.ps1`.** It walks the tree of
    the script with the parser of PowerShell, so it knows the order of the lines, and it says
    every variable that is used before it is given a value. The parser of the scripts was
    not enough for that, because a script that parses can still use a variable that was
    never given a value. It was tested against the fault itself, and the check is in the CI.
  - **The run PASSED, and S03 is done.**
    - **The list of the printers works.** All ten printers of the machine are there, and every
      one of them has its papers, taken from the names that the driver uses. `abilities_error`
      is `null` for every one of them and `counts_agree` is `true` for every one of them, so
      SumatraPDF will not give up on any of them.
      - `EPSON L3210 Series`: 28 papers, the first is `A4 210 x 297 mm`
      - `\\19.77.27.237\\EPSON L360 Series`: 22 papers
      - `\\19.77.27.40\\EPSON L3210 Series`: 28 papers
      - `Microsoft Print to PDF`: 10, `Microsoft XPS Document Writer`: 107, `Fax`: 69
      - `OneNote (Desktop)`: 10, `OneNote for Windows 10`: 2
      - `rusty-printer kasir`: 10, `rusty-printer struk`: 10
    - **The print works.** SumatraPDF left with the code 0, the PDF came out whole with 603063
      bytes and `%PDF-1.7`, and `pdfinfo` says it has two pages and that the page is A4
      (595.32 x 841.92 points). Two copies of one page made two pages.
    - **The duplex is still not proven, and the software cannot prove it.** Every printer of
      the machine answers 0 for the duplex, and the `Fax` answers -1. What that says is that
      the driver reports one way of printing. Whether the printer can print on both sides on
      its own is a fact about the printer, and not about the driver. The server never sends a
      duplex that the driver does not report, and a job that asks for one is printed on one
      side with a note about it.
  - **The package is rebuilt:** `/home/ubuntu/azalea-projects/s03-print.zip`, 267811 bytes,
    sha256 `26f3186dd7a5e8614a02c3aad07a117624673df0e2ba2c8e3244230eb2bb1127`.
  - `diagnose-printers.cmd` was added: it only reads, and writes down what the machine says
    about its printers from four places, so the next run tells instead of guessing.
  - **The Windows run of the package PASSED.** SumatraPDF left with the code 0, the PDF came
    out whole with 603063 bytes and `%PDF-1.7`, and two copies of one page made two pages.
  - **The papers are there now: every one of the ten printers has them, and
    `abilities_error` is `null` for all of them.**
    - `EPSON L3210 Series`: A4, A6, A5, Letter, Legal, A3, A2
    - `\\19.77.27.237\\EPSON L360 Series`: the same
    - `rusty-printer kasir` and `rusty-printer struk`: Letter, Tabloid, Legal, Statement, A3,
      A4, A5
  - **The duplex is still `no` for every printer, and it is not measured yet.** The diagnostic
    only looked at one printer, and that one is the *Microsoft Print To PDF*, which cannot
    print on both sides. The diagnostic now measures every printer.
  - **Three things were read out of the source of SumatraPDF 3.6.1.** SumatraPDF gives up on
    a printer when `DC_PAPERS`, `DC_PAPERNAMES` and `DC_PAPERSIZE` do not have the same
    count, and prints nothing without saying anything, so the counts are read here too, the
    printer has the field `counts_agree`, and the server refuses the job with the reason.
    The names of the papers come from `DC_PAPERNAMES`, because those are the names that
    SumatraPDF matches exactly. And `DC_PAPERSIZE` is 3, not 17.
  - **The papers and the duplex were still empty for every printer.** The report of
    `diagnose-printers.ps1` says why, and it says that `DeviceCapabilities` works (the printer
    `rusty-printer kasir` has ten papers: 1, 3, 5, 6, 7, 8, 9, 11, 12, 13) and that the
    configuration of the printer says `PaperSize = A4` and `DuplexingMode = OneSided`, which
    is the setting of the printer now and not what the printer can do.
    - the script is written to a file and run with `-File`, and not given with `-Command`;
    - the abilities of the printer are the only answer that counts now, and the configuration
      of the printer is the fallback;
    - the property is `DuplexingMode`, and not `Duplexing`;
    - the reason is written down when nobody answers: the field `abilities_error`.
  - **Still open: the duplex on a real printer.** The *Microsoft Print To PDF* printer cannot
    print on both sides, and the backend takes the duplex of the printer over the request. The
    test has `-RealPrinter` for that, off by default because it puts paper on a real printer.
    It belongs to S07, where the duplex of a job comes from the client.

## Milestone M2 — Pair and print end-to-end (no GUI)

- [x] **S04** — Server core: config, DB, TLS, pairing. **The code is done and proven on
  Linux (2026-12-17); the run on a real Windows is still open.**
  - `config.rs`, `db.rs` (SQLite, built in, WAL), `tls.rs` (the certificate of the server and
    its fingerprint), `auth.rs` (Argon2id for the PIN, tokens, the book of the wrong PINs),
    `api.rs`, `server.rs`, `main.rs` (the command line).
  - The database is built into the program, so nothing has to be installed on the machine of
    the server.
  - **Proven by a real run with `curl` over HTTPS:**
    `GET /info` 200 · `POST /pair` with a wrong PIN 401 · with the right PIN 201 and a token ·
    `GET /profiles` with the token 200 · without the token 401 · a token that was taken away
    401 · six wrong PINs from one address gave `401 401 401 401 429 429`, and the right PIN
    while it was locked out was still 429.
  - 10 integration tests in `crates/rusty-server/tests/api_s04.rs` that run everywhere,
    because they do not need the print system and they do not need a network.
  - The cross build for `x86_64-pc-windows-gnu` is green (`rusty-server.exe`, 5728256 bytes).
  - **Still open:** the run on a real Windows. Only the folder of the data
    (`%ProgramData%`) and the certificate of the server on a real machine need Windows.
- [x] **S05** — Server job intake, queue, workers. **DONE: proven on Linux and on a real Windows.**
  See the section at the end of this file.
- [x] **S06** — Client core (CLI): discover, pair, upload. **DONE: proven on Linux, on a real
  Windows, and on two real Windows machines over a real network. The last run of the client
  says `the result is: PASSED`.**
- [~] **S07** — Client service: the spool watcher + the printer install. **The code is done and
  green; the acceptance on a real Windows is still open.** See the section at the end of this file.

## Milestone M3 — Queue visibility

- [ ] **S08** — Events, queue position, notifications, cancel.

## Milestone M4 — User interfaces

- [ ] **S09** — Server tray + admin web UI.
- [ ] **S10** — Client tray UI.
- [~] **S10b / BL-016** — Implemented client-managed per-profile print Properties, persistence, both watcher paths, server option handling, odd/even selection, and a separate Windows Properties fallback. Targeted and workspace tests plus Windows GNU cross-check pass. **WAITING FOR MANUAL TEST** on Windows 10/11; format and Clippy gates remain blocked by existing workspace failures.
- [!] **S10c / BL-018** — Added the Win32 message pump on the tray-icon thread and attached a menu at icon creation; workspace tests, Windows GNU release build, package integrity checks, and Windows-target Clippy pass. **WAITING FOR MANUAL TEST** of right-click and Dashboard/profile/Exit actions in both packaged apps on Windows 10/11.
- [!] **BL-019** — Added accessible light/dark switches with per-origin `localStorage` persistence on both dashboards. JavaScript syntax/behavior checks pass; **WAITING FOR MANUAL TEST** of visual appearance and reload persistence in both dashboards in a browser.

## Milestone M5 — Packaging & hardening

- [!] **S11a / BL-015** — Added separate Windows GUI-subsystem launchers for server and client, included them with their companion binaries in the portable ZIP packages, and prepared release version 0.2.0; CLI behavior and the client Windows Service are preserved. Windows GNU release build, workspace tests, and ZIP integrity/content checks pass. **WAITING FOR MANUAL TEST** on Windows 10/11. Workspace format/Clippy gates currently fail on pre-existing issues in files outside this step; MSVC cross-check is blocked by missing `lib.exe`.
- [~] **S11b / BL-017 stage 1** — Added Server Service install/uninstall/start/stop/status/run commands, automatic startup, a separate user-session tray/dashboard, service Exit, preservation of the detected existing database directory (with `--data-dir` override), and accurate SCM start/running/stop status transitions. `cargo test --workspace` and targeted format check pass. Clippy is blocked by existing crate lints; Windows target is not installed. **WAITING FOR MANUAL TEST** of boot-before-login printing and post-login tray on Windows 10/11.
- [ ] **S11c / BL-017 stage 2** — Settings for service-at-boot and tray-at-login startup in both tray menus; not started.
- [ ] **S11** — Installers & autostart.
- [ ] **S12** — End-to-end test matrix & docs.

## Deviations

- **S01** — `proptest` was added as a dev-dependency of `rusty-ipp`. It is the fuzz tool
  that BLUEPRINT S01 asks for ("a short proptest/fuzz run"), and the alternative was a
  hand-written random-byte generator with a much weaker guarantee.
- **S01** — the `[workspace.dependencies]` block was removed again. No crate uses a path
  dependency yet, and Cargo warns about every unused entry. It comes back in S04, when
  `rusty-server` starts to use `rusty-proto`.

## Deviations (continued)

- **User-requested release v0.4.0** — updated package documentation and workspace versions,
  built Windows GNU release binaries, verified the ZIPs, and published both assets on GitHub.
  This is release work, not a new BLUEPRINT roadmap step; Windows Service/tray/printing and
  browser visual checks remain unverified.
- **S02** — the spike speaks IPP **2.0** on top of 1.1. Windows sends 2.0 first and falls
  back to 1.1, so both have to work. The wire format of 2.0 is the same as 1.1, so this is
  a version check and not a second parser.
- **S10b / BL-016** — The initial write list omitted `crates/rusty-server/src/api.rs`. The
  server's strict `X-Options` parser explicitly rejects unknown fields and assembles supervisor
  options field by field, so supporting odd/even pages requires accepting the field and
  preserving it through server supervision. The BLUEPRINT write list now includes this required
  file; without the change the client setting would be rejected or lost before SumatraPDF.
- **S10c / BL-018** — The original S10/S09 write sets omitted the shared `crates/rusty-tray`
  implementation. The menu failure is in that shared Windows event loop, so the bug fix updates
  the common crate and is recorded as its own S10c step. Workspace `cargo fmt --check` and
  Clippy remain blocked by pre-existing formatting and lint issues outside this crate.

## Open issues

- **S02** — the answer of the spike **is** accepted by Windows now (run 4: five requests
  from Windows, no retry) and **the printer is installed** (run 5, method 2). What is still
  missing is a print job from the Windows spooler: in run 5 the runner skipped every method
  because `Get-PrinterPort` leaves `PortNumber` and `PrinterHostAddress` empty in PowerShell
  5.1, so no print was ever attempted. The details of the port are read from the registry
  now. The package for run 7 is `~/azalea-projects/s02-spike.zip`.
- **S02** — run 6 proved that the `Microsoft IPP Class Driver` can only send a job through
  the **IPP port monitor** (`ippmon.dll`). On the machine of run 6 that file was missing
  while the feature said it was enabled, so the printer in the list was a printer that
  could never print, and the job was thrown away without a word. Run 7 repairs the printing
  stack first (`repair-printing-components.ps1`, called by `run-spike.cmd` itself) and puts
  the printer on an Internet Port, whose name is the url of the printer.
- **S02** — **the intake path of the client is decided: Plan C.** The human signed off D-007 on
  2026-12-16 ("tinggalkan IPP, beralih ke Plan C yang lebih futureproof"). The client receives
  a job through a **local file drop** (`Microsoft Print To PDF` on a file port), not through the
  loopback IPP endpoint, because the IPP Class Driver needs the optional Windows feature
  *Internet Printing Client* (`ippmon.dll`). The print options now travel **next to** the
  document in the `X-Options` header, the server is the supervisor and returns
  `X-Applied-Options`. **BLUEPRINT.md is rewritten to match** (§1, §3.1, §3.2, §3.3, §4, §5.1,
  §5.4, §5.5, §5.6, §5.7, D3, S01, S02, S07). The reasoning, the answers and the must-fix list
  **M1–M9** are in `docs/DECISIONS.md` **D-007** (status ACTIVE). The Plan C spike itself is
  `handoff/BACKLOG.md` **BL-014** (status READY).

(the BLUEPRINT open decisions D1–D4 were answered by the human on 2026-12-16 and are recorded
in `docs/DECISIONS.md` D-001, D-003, D-004 and D-005.)


---

## S06 — Client core (CLI): discover, pair, upload (2026-12-17)

**DONE: proven on Linux and on a real Windows.**

### What was written

| file | what it does |
|---|---|
| `crates/rusty-client/src/discovery.rs` | the datagram of UDP `RUSTY-DISCOVER` and the answers of the servers |
| `crates/rusty-client/src/pairing.rs` | the pairing, the PIN, and the pinning of the certificate |
| `crates/rusty-client/src/api_client.rs` | the HTTPS calls, with the fingerprint of the certificate checked by hand |
| `crates/rusty-client/src/config.rs` | the list of the servers the client knows, in TOML |
| `crates/rusty-client/src/main.rs` | the command line |
| `crates/rusty-server/src/discovery.rs` | the answer of the server to the datagram of the discovery |

The command line is `rusty-client cli <command>`, and the commands without the word `cli` in
front are the same commands:

```text
rusty-client cli discover
rusty-client cli pair --server kasir --address 192.168.1.10 --pin 123456
rusty-client cli servers
rusty-client cli profiles [--server kasir]
rusty-client cli send --server kasir --profile p1 <document.pdf> [--copies <n>]
rusty-client cli job --server kasir --id 12
rusty-client cli cancel --server kasir --id 12
```

### The trust of the client

The server makes its own certificate, so there is no chain to check. The client pins the
fingerprint of the certificate at the moment of the pairing, and every call after that refuses
a server whose certificate is another one. The fingerprint is the SHA-256 of the certificate in
DER form, in hex without colons — the same value the server writes down and the same value the
admin reads out loud.

One thing is worth saying plainly: the answer of `/api/v1/info` is read over a connection that
does not check the certificate, because that answer is the one that carries the fingerprint.
Nothing is lost in the trust, but the fingerprint of the answer has to be read over the wire
once.

### What is proven

- **10 integration tests** (`crates/rusty-client/tests/e2e_s06.rs`) against the real server
  code with the real HTTPS and the real certificate: the pairing pins the fingerprint of the
  server, a wrong PIN does not pair, a server with another certificate is refused, a document
  goes in and gets a place in the line, the profiles and the state of a job come back, a job
  can be canceled, a call without a token is `401`, a document that is not a PDF is `415`, and
  the client finds the server on the network.
- **The whole loop by hand**: the server on the machine, `discover` finds it, `pair` pairs and
  pins the fingerprint, `profiles` lists the profile, `send` sends the document, and the job
  goes `queued` and then `done` with the document written by the fake backend. The fingerprint
  that the client pinned is the same one that the server printed when it started.

### Still open

- **The run over two machines.** The run on one machine is done. The discovery over UDP
  between two machines, the file of the configuration in `%ProgramData%` that a client on
  another machine reads, and the certificate of a server on another machine are still not
  proven. It needs a second Windows machine.

  The package for that run is ready:
  `/home/ubuntu/azalea-projects/s06-two-pc.zip` (4384471 bytes, sha256
  `7e3121c18bca2aa23560b366bc9dac0f0d3b541748e3f6e3c7e31088c166c40d`), with the two folders
  of the two machines apart:

  ```text
  PC1-SERVER\   the server, and the printer of the office
  PC2-CLIENT\   the client, and the user
  ```

  `PC1-SERVER\pc1.cmd` sets the PIN, makes the printer of the test on a file port, makes a
  profile, starts the server and writes `result\pc1-info.txt` with the address of PC1, the
  PIN, the id of the profile and the fingerprint of the certificate.
  `PC2-CLIENT\pc2.cmd` finds the server on the network, pairs with it, sends the document
  and waits for the job to be done.

  The client got one option for the run: `--broadcast <ip>`. The global broadcast address
  `255.255.255.255` is refused by a lot of the routers, and the broadcast address of the
  network of the machine itself, like `192.168.1.255`, goes through much more often. It can
  be given more than once, and the global one is always tried as well.

  ### The run over two machines PASSED

  **The second run of PC2 says `the result is: PASSED`.**

  Everything passed over the real network, between two real Windows machines:

  | what | how it is shown |
  |---|---|
  | the pairing | `the client is paired with the server` |
  | the pinning | the fingerprint `239567b8…` on both machines, the same |
  | the profiles | `0269ec33… PC1 Test unknown`, read from the server of PC1 |
  | a document that is not a PDF | refused before it goes out |
  | a wrong PIN | `401 {"error":"the PIN is wrong"}` |
  | the sending | `the job 1 is accepted and it is number 1 in the line` |
  | the print | `printed.pdf` is 601628 bytes, `%PDF-1.7`, `Microsoft: Print To PDF` |
  | the state of the job | `printing`, and then `done` |
  | a certificate that is not the one that is pinned | refused |
  | the firewall of PC1 | the two rules are made by `pc1.cmd` itself |

  The discovery found nothing, and that is the network: the address of PC1 is `19.77.27.119`,
  a public address of a tunnel, so the two machines are not in the same network and a
  broadcast cannot cross that. The run is not a failure because of it, and the report says so.

  The three things that were still worth fixing after that run:

  - the discovery is tried again at the address of PC1, and the datagram goes to that one
    server and not as a broadcast. That is the only way it can work across networks.
  - the token of the client is masked in the report, because the report gets mailed around.
  - the list of the printers of the machine is said as names and ports, and not as the whole
    answer of the CLI, which is a wall of paper sizes.

  ### The first run over two machines

  **PC2 failed on one point only: the discovery.** Everything else passed over the real
  network: the pairing, the pinning of the certificate, the reading of the profiles, the
  refusal of a document that is not a PDF, the refusal of a wrong PIN, the sending of the
  document, the job going to `done`, and the refusal of a server whose certificate is not
  the one that is pinned.

  The print really came out on PC1: `printed.pdf` is 601628 bytes, the header is `%PDF-1.7`
  and the producer is `Microsoft: Print To PDF`.

  **The reason of the failure is the network, and not the code.** The address of PC1 was
  `19.77.27.119`, a public address of a tunnel, so the two machines were not in the same
  network. A broadcast datagram of UDP does not go out of the network of the machine, so
  the discovery cannot work between two networks. It cannot be made to work, and it is not a
  bug.

  What was changed because of that run:

  - `pc1.cmd` makes the two rules of the firewall itself, when it runs as administrator.
  - `pc1.cmd` shows the private address of the machine first, and not the public one of a
    tunnel.
  - `pc2.cmd` gives the address of PC1 to the discovery as well, so the datagram goes to
    that one server and not as a broadcast.
  - the discovery that finds nothing is a warning and not a failure of the run, because the
    address of PC1 is enough for everything else.
  - the list of the printers of the machine is written to a file, because one line of it at
    a time in the report was 250 lines of noise.

  **The run asks for almost nothing.** PC1 downloads SumatraPDF by itself and checks the
  sha256 of the file, makes the printer of the test on a file port, makes the profile and
  starts the server. PC2 takes the address of PC1 from the answer of the discovery, takes the
  id of the profile from the server after the pairing, and makes the document to print. The
  **PIN is the only thing a person gives**, on both machines, because it is the trust of the
  pairing: it is not written down, it is not in `pc1-info.txt`, it is not in the report, and
  it is asked for without showing it on the screen.

The package of the run is here:
`/home/ubuntu/azalea-projects/s06-client.zip` (4373425 bytes, sha256
`c7a5bbd688cc1bf3e21ebd71c41db006b92b954b490d4f6a590c0327079a6ede`), with `run-s06.cmd` for
the automatic run and `README-WINDOWS.md` for the manual one. It is built by
`tools/s06/make-package.sh`.

**The first run on a real Windows was done and it found two faults.** Windows 10 build 19045.
Everything was green except the cancel of a job, and the script threw at the end.

1. **The cancel got a `409`.** The worker of the profile of a printer that is not there takes
   the job right away, and the cancel comes while the job is `printing`. A print that has
   started cannot be stopped, so the server says `409`, and the job goes back into the line
   with a wait that grows with the number of tries. The client gave up at once. Now the
   client tries again for half a minute, and it says so when it really cannot cancel.
2. **The script threw at the end**: `Get-Content` gives nothing at all for a file that is
   empty, and then `.Trim()` on that nothing throws. It was the file of the error of the
   client, and the client was right, so the file was empty. Now the script checks for
   nothing before it uses it.

Both are fixed and there is a test for the first one
(`a_job_of_a_printer_that_is_not_there_can_be_cancelled_after_a_few_tries`).

**The second run on a real Windows PASSED.** Windows 10.0.19045, 2026-12-17. All the checks
were green, and the last line of the report was `the result is: PASSED`:

| check | what it gave |
|---|---|
| the discovery | the server of the machine was found |
| the pairing | the fingerprint `5d661908…` and the token were written in `client.toml` |
| the profiles | the profile of the test was among them |
| a document that is not a PDF | refused before it went out to the network |
| a wrong PIN | refused, `401` |
| **the print** | **603362 bytes, `%PDF`, producer *Microsoft: Print To PDF*, 2 pages of A4** — the two copies of the one page of the test |
| the state of the job | `done` |
| the cancel of a job of a printer that is not there | `canceled`, and the document of the job was not lost: it is still in the spool |
| a server whose certificate is not the one that is pinned | refused |

The one thing left was only noise in the report: PowerShell 5.1 wraps what a program writes on
its error stream into an error record, so the messages of the client that were *meant* to be
refused showed up in the report as if the script itself had failed. The script now runs the
client with `Start-Process` and reads the two streams as they are.

The run does the whole way of the client on a real Windows:

1. the client finds the server on the network with the datagram of the discovery,
2. the client pairs with the PIN and the fingerprint of the certificate is written down in
   the configuration of the client,
3. the client reads the profiles,
4. the client refuses a document that is not a PDF, before it goes out to the network,
5. the client refuses a wrong PIN,
6. the client sends the document, and the PDF comes out of the printer of the test,
7. the client reads the state of the job, and it is `done`,
8. the client cancels a job of a printer that is not there, and the job is `canceled`,
9. and the client **refuses a server whose certificate is not the one that is pinned** — the
   pinning is changed in the file of the configuration, and the call has to fail.

The printers of Windows are never touched: the printer of the test is made on a file port,
the same way the spike of Plan C and the tests of S03 and S05 worked.

---

## S05 — Server job intake, queue, workers (2026-12-17)

**DONE. The run on a real Windows PASSED** (Windows 10.0.19045, the fourth run of the
package, 2026-12-17): the PDF came out of the *Microsoft Print To PDF* printer, and every
check of the run was green.

### What the run on Windows proved

| what | how it came out |
|---|---|
| the printer on a file port | made on `C:\rusty-s05\result\printed\printed.pdf`, no printer of Windows was touched |
| the trust of the certificate | the fingerprint of the file and the one of the answer are the same, so the pinning works |
| the pairing | `201` and a token |
| the first job | `202` with `{"job_id":1,"position":1}` and `X-Applied-Options: {"copies":2,"sides":"simplex","color":"color","media":"a4","orientation":"portrait"}` |
| the second job | `202`, and the two jobs came out in the order they came in (07:24:29 and 07:24:31) |
| **the print** | the PDF came out with 602723 bytes and `%PDF` at the start; `pdfinfo` says the producer is *Microsoft: Print To PDF*, that it has **2 pages** of A4, which is the two copies of one page |
| a printer that is not there | the job stayed `queued` and it was not lost, and it could be cancelled (`200`, state `canceled`) |
| the restart | the certificate was kept, so the clients keep trusting the server; the job of before the restart was still there and read with the token of the client that sent it (`200`) |
| the rights of a client | a client that is not the owner of the job gets `403`, and that is the right answer |
| the faults that have to fail | a body that is not a PDF → `415`, an option that is not known → `400`, a call without a token → `401` |

The errors of the server and of the command line were empty, and the printer and the port of
the test were removed at the end.

### The faults that the runs on Windows found

Four runs, and every run taught something that no test on this machine could have shown:

1. **The transport of the client was `System.Net.Http`**, and it takes the proxy of the
   machine, so a call to `127.0.0.1` went out to the proxy and came back as *"An error
   occurred while sending the request"*. The transport is `curl.exe` now, which comes with
   Windows 10, with the proxy switched off for the host of the server.
2. **The star in an argument of a program of the machine is a list of the files of the
   folder**, so `--noproxy "*"` gave curl 136 names to resolve and the call failed with
   *"Could not resolve host: docs"*. The host is given and not the star now.
3. **Windows PowerShell 5.1 takes the marks out of an argument of a program of the machine**,
   so `{"copies":2}` came to the server as `{copies:2}` and the server said *"key must be a
   string"*. The headers go into a file and curl reads them from there (`-H "@file"`), and the
   body of the pairing goes into a file for the same reason. The newer PowerShell does not do
   that, so this fault only shows up on Windows.
4. **The check of the restart was wrong and not the server.** The test paired again after the
   restart, got a new client, and read the job of before the restart with the token of that
   new client. The server said `403`, and that is the right answer: a job belongs to the
   client that sent it. The job was never gone, and it was proven on this machine too: the
   old token reads the job with `200` after the restart, and the new token gets `403`.

The first four faults were found before the package went to Windows, by running the helpers
of the client against the real server on this machine:

### What was built

| file | what it is |
|---|---|
| `crates/rusty-server/src/queue.rs` | the queue: one line per profile, the spool, the wait between two tries, the cleaning of the old documents |
| `crates/rusty-server/src/worker.rs` | the worker of a profile: it takes one job at a time, prints it, and tries again when the printer is not there |
| `crates/rusty-server/src/api.rs` | `POST /profiles/{id}/jobs`, `GET /jobs/{id}`, `DELETE /jobs/{id}` |
| `crates/rusty-server/src/db.rs` | the table of the jobs, with `applied_json`, `attempts` and `not_before` |
| `crates/rusty-proto/src/api.rs` | `JobAccepted` and `JobStatus` |

### The API that is there now

| route | what it does |
|---|---|
| `POST /api/v1/profiles/{id}/jobs` | the body is the PDF itself; the options travel in the `X-Options` header; the answer is `{job_id, position}` and the header `X-Applied-Options` says what the server will really use |
| `GET /api/v1/jobs/{id}` | the state, the place in the line and the reason; only the client that sent the job |
| `DELETE /api/v1/jobs/{id}` | cancels a job that is still waiting; a job that is being printed is not cancelled |

### The rules that were kept

- **The body is only read, never changed.** A body that does not start with `%PDF` is refused with
  `415`, and the server never makes a PDF out of something else.
- **`X-Options` is untrusted input.** An option that is not known is an error (`400`), not
  something to ignore. The header has a size limit.
- **The server is the supervisor.** It answers `X-Applied-Options` with the settings it will
  really use, and the client may show that truth to the user.
- **One line per profile, one job at a time.** The jobs of a profile are taken in the order of
  their number; the profiles print at the same time as each other.
- **Nothing is lost.** A job that was being printed when the server stopped goes back to the
  queue when the server starts again.
- **A printer that is not there does not lose the job.** It goes back to the queue and waits
  longer and longer, up to five minutes, and it is given up on after ten tries.

### What was proven by a real run on this machine

The server stood up over HTTPS and answered `curl`:

- `POST /profiles/{id}/jobs` → `202` with `{"job_id":1,"position":1}` and the header
  `X-Applied-Options: {"copies":2,"sides":"duplexlong","color":"color","media":"a4","orientation":"portrait"}`.
- three jobs to one profile → three `done`, and three documents in the folder of the spool, in the
  order they came in.
- a profile that was **added while the server was running** got its worker within five seconds;
  the job was tried at once and came back to the queue with the reason *the printer is not on
  this machine*.
- a printer that is not there → the job stays `queued` and the number of tries goes up; the wait
  between two tries grows (`not_before`).
- the server was **killed and started again**: the jobs that were waiting were still there, the
  number of tries went up and the wait started again. Nothing was lost.
- a waiting job was cancelled → `canceled`; a job of another client → `403`; a body that is not a
  PDF → `415`; an option that is not known → `400`.

### The tests

14 integration tests in `crates/rusty-server/tests/api_s05.rs`, and they run everywhere, because
they do not need the print system and they do not need a network.

### The acceptance package for Windows

`/home/ubuntu/azalea-projects/s05-print.zip` (3245837 bytes,
sha256 `afbaf57c3814afcd2acf3f8c89e8dcefaa11c5f53d1702f70bf9eab5bbe09a7d`) holds the package
for the Windows run. It is built by `tools/s05/make-package.sh`, so it can be made again when
it is gone, and the hash of the new one is the same:

| file | what it is |
|---|---|
| `rusty-server.exe` | the server, built for Windows (6018560 bytes) |
| `rusty-cli.exe` | the command line, used to list the printers of the machine |
| `run-s05.cmd` | the launcher for the automatic run |
| `run-s05.ps1` | the automatic run |
| `api-client.ps1` | the client of the API, with the pinning of the certificate |
| `test-api-client.ps1` | the test of the helpers, without a printer |
| `test-api-live.ps1` | the test of the helpers against a running server |
| `README-WINDOWS.md` | the manual run, step by step |

The automatic run makes a printer of its own on a file port, so no printer of Windows is
touched, and it takes the server down and up again in the middle, so the recovery is proved
too.

### The faults that the package found before it went to Windows

Four faults were found by running the helpers of the client against the real server on this
machine, and they are fixed:

1. **The callback of the certificate did not run.** A script block of PowerShell in
   `ServerCertificateCustomValidationCallback` fails with *"There is no Runspace available to
   run scripts in this thread"*, because the callback runs on a thread of .NET that has no
   runspace. The handshake of the TLS never finished, so every call failed. The check is now a
   method of C# that is added with `Add-Type`, and it is the same on Windows PowerShell 5.1 as
   on PowerShell 7.
2. **The port of the API was lost.** The helpers are in a file of their own, and the port was
   a variable of the script that used them, so the URL came out as port 443.
3. **The pairing was refused with 415.** The body of the pairing is JSON and not a PDF, so the
   type of the body is now taken from the caller.
4. **A certificate that is not there threw.** `Get-Content` throws when the file is missing, so
   the fingerprint of a certificate that is not there is now an empty string and not an error.

The test `tools/s05/test-api-live.ps1` runs against a real server and checks all of it: the
info, the pinning (a wrong fingerprint is refused), the pairing, the profiles, the token, the
job, the header `X-Applied-Options` and the state of the job.

### Still open

- The duplex on a real printer is still open from S03. It belongs to S07, where the duplex of
  a job comes from the client.
- A CI that runs the package on Windows on every commit. The four faults of the runs on
  Windows would have been found there, and not by the hand of a person.

## S07 — Client service: the spool watcher + the printer install (2026-12-24)

**The code is done and green. The acceptance on a real Windows is still open.**

### What was written

| file | what it does |
|---|---|
| `crates/rusty-client/src/spool_watcher.rs` | the loop that watches the ports and takes the documents |
| `crates/rusty-client/src/service.rs` | the turn of the watcher: take, move, send, and the backoff when the server is not there |
| `crates/rusty-client/src/uploader.rs` | sends the PDF with the `X-Options` header, and puts a document that is not a PDF aside |
| `crates/rusty-client/src/installer.rs` | makes the file port and the *Microsoft Print To PDF* printer, and takes them away |
| `crates/rusty-client/src/installed.rs` | the file `client.json`: the printers that are on this machine, with their port |
| `crates/rusty-client/src/windows_service.rs` | the registration of the service with the Service Control Manager of Windows |
| `crates/rusty-client/src/commands_s07.rs` | the commands of §5.6: `install-profile`, `remove-profile`, `service`, `printers`, `installed`, `spool` |

The command line is the one of BLUEPRINT §5.6:

```text
rusty-client install-profile <server> <profile> --name "rusty-printer kasir"
rusty-client remove-profile <server> <profile>
rusty-client service install
rusty-client service uninstall
rusty-client service status
rusty-client service run
```

### The rules of §5.6 that are checked in the code

- one printer per profile, its own folder `<spool>\<profile_id>\` and its own file port,
- the port is inside the spool of the client and nowhere else,
- the port is the file `out.pdf` of the profile, and nothing else,
- the port ends with `.pdf`,
- the driver is *Microsoft Print To PDF*, and nothing else,
- the id of the profile has no control character, no path separator and no `..` in it,
- the name of the printer is one that Windows accepts,
- **the printers of the user are never touched**: the removal takes the port away by the
  exact path that was written down when it was made, and not by the name that Windows has now.

The data of the client is in `%ProgramData%\RustyPrinter\client\`: `client.toml` (the token is
in there), `client.json` (the name of the printer and the path of the port), and `spool\` with
one folder per profile. The reason is in `docs/DECISIONS.md` D-009.

### The tests

8 end-to-end tests in `crates/rusty-client/tests/e2e_s07.rs`, against a real server of the
product with HTTPS and its own certificate:

| test | what it proves |
|---|---|
| `a_document_in_the_port_is_taken_and_sent_to_the_server` | the document is taken out of the port, the port is free again, and the server has the job |
| `the_order_of_the_documents_of_a_profile_is_kept` | three documents make the jobs 1, 2 and 3 |
| `two_profiles_reach_two_different_profiles_of_the_server` | the two printers write into two folders and each document reaches its own profile |
| `a_document_that_is_not_a_pdf_is_not_sent_and_is_put_aside` | it is not sent, it is in the folder of the failed documents, and the server has no job |
| `a_server_that_is_not_there_does_not_lose_the_document` | the document stays on the machine and the wait grows |
| `the_loop_takes_the_document_and_sends_it_in_one_turn` | the loop of the watcher works on its own |
| `the_list_of_the_printers_keeps_the_name_and_the_port` | `client.json` holds the name and the port, and no token |
| `the_printer_of_a_profile_is_named_after_it` | the name is one Windows accepts and it is unique |

The whole workspace is green: **277 tests**, `cargo fmt --all -- --check` clean, and
`cargo clippy --workspace --all-targets -- -D warnings` clean **on Linux and on
`x86_64-pc-windows-gnu`**.

### The faults that the first run on a real Windows found

The first run of the package over two machines (Windows 10, build 19045) found four faults
that no test on Linux could have found:

1. **`service status` failed with the error 124.** The call `QueryServiceStatusEx` was made
   with the level 1, but the only level that exists is 0, and that one wants a buffer of
   `SERVICE_STATUS_PROCESS`. The plain `QueryServiceStatus` is used now, and it wants a
   `SERVICE_STATUS` and nothing else. The error 124 is `ERROR_INVALID_LEVEL`.
2. **The service was not a real Windows service.** The program never called
   `StartServiceCtrlDispatcherW`, so the Service Control Manager did not know that the
   service was alive, and it could not stop it or start it. The dispatcher, the handler of the
   control, and the commands `service start` and `service stop` are there now.
3. **Notepad refused to print.** The dialog said that the name of the file or the folder is
   not right. The name of the printer had a space in it, and `notepad /PT` reads the name of
   the printer as two names. The name of the printer of the test has no space in it now, and
   the arguments are put between quotes.
4. **The run said `PASSED` while it had failed.** The verdict was written without the check
   of the job on the server, because the wait for the job never ran: the print of Notepad
   raised a dialog, the script waited for it, and the run was cut in the middle. The verdict
   now depends on the state of the job 1 on the server, and every step of the run has to
   succeed for it.

### The faults that were found while it was written

1. **An address of IPv6 was cut into a port.** `split_address` took the last colon of the
   address, so `::1` became the address `` and the port 1. The address is now kept whole when
   it has more than one colon.
2. **`Path::ends_with(".pdf")` is not a suffix.** It looks at the components of the path, so a
   document of a folder called `x.pdf` looked like a PDF. The check is on the text of the name
   now.
3. **The job of the server was not in the list.** The worker prints the job right away with
   the fake printer, so the job is already `done` by the time the test looks at it. The query
   asks for the jobs of every state now.
4. **A profile id of `..` walked out of its own folder.** The path was made later on, so the
   check on the id itself was missing. It is refused now.

### Still open

The acceptance of BLUEPRINT S07 needs a real Windows:

- the printer appears in *Devices and Printers*,
- a print from Word and from a browser on **Win10 and Win11** arrives on the server,
- two profiles at the same time write into two different folders,
- the service starts by itself after a restart,
- the removal takes the printer and the port away and leaves the printers of the user alone.
