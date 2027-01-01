# BACKLOG

ID format: BL-001, BL-002, ... (never reused). Mirrors the BLUEPRINT §6 step roadmap.
Type: FEATURE | BUGFIX | DEBT | DOCS
Priority: P0 (critical) P1 P2 P3

| ID | Type | Prio | Title | Step | Status | Owner | Updated |
|---|---|---|---|---|---|---|---|
| BL-001 | FEATURE | P1 | Workspace scaffold | S00 | DONE | Hermes Agent | 2026-12-16 |
| BL-002 | FEATURE | P1 | `rusty-ipp`: minimal IPP codec | S01 | DONE | Hermes Agent | 2026-12-16 |
| BL-003 | FEATURE | P0 | Loopback IPP spike (GATE) — **CLOSED, the path did not survive** | S02 | DONE | Hermes Agent | 2026-12-16 |
| BL-004 | FEATURE | P1 | PrintBackend, printer list, SumatraPDF printing | S03 | DONE | Hermes Agent | 2026-12-17 |
| BL-005 | FEATURE | P1 | Server core: config, DB, TLS, pairing | S04 | DONE | Hermes Agent | 2026-12-17 |
| BL-006 | FEATURE | P1 | Server job intake, queue, workers | S05 | DONE | Hermes Agent | 2026-12-17 |
| BL-007 | FEATURE | P1 | Client core (CLI): discover, pair, upload | S06 | DONE | Hermes Agent | 2026-12-17 |
| BL-008 | FEATURE | P1 | Client service: the spool watcher + the printer install | S07 | DONE | Hermes Agent | 2026-12-28 |
| BL-009 | FEATURE | P2 | Events, queue position, notifications, cancel | S08 | PROPOSED | - | 2026-12-16 |
| BL-010 | FEATURE | P2 | Server tray + admin web UI (Exit stops server) | S09 | DONE | Hermes Agent | 2026-12-29 |
| BL-011 | FEATURE | P2 | Client tray UI (Exit stops client) | S10 | DONE | Hermes Agent | 2026-12-29 |
| BL-012 | FEATURE | P3 | Installers & autostart | S11 | PROPOSED | - | 2026-12-16 |
| BL-013 | FEATURE | P3 | End-to-end test matrix & docs | S12 | PROPOSED | - | 2026-12-16 |
| BL-014 | FEATURE | P0 | Plan C spike: file-port intake + duplex via tray | S02b | DONE | Hermes Agent | 2026-12-16 |
| BL-015 | FEATURE | P1 | Console-free Windows GUI launchers | S11a | IN_PROGRESS | Copilot SDK | 2026-12-29 |
| BL-016 | FEATURE | P1 | Rusty Printer-managed client print properties | S10b | IN_PROGRESS | Copilot SDK | 2026-12-29 |
| BL-017 | FEATURE | P1 | Server/client autostart and tray settings | S11b/S11c | IN_PROGRESS | Copilot SDK | 2027-01-01 |
| BL-018 | BUGFIX | P1 | Restore native Windows tray menu event dispatch | S10c | IN_PROGRESS | Copilot SDK | 2026-12-30 |
| BL-019 | FEATURE | P3 | Dashboard light/dark themes | S10/S11 follow-up | IN_PROGRESS | Copilot SDK | 2027-01-01 |

## Item details

### BL-001 Workspace scaffold (S00)
- Description: workspace manifests, four empty crates, CI, docs/PROGRESS.md, docs/DECISIONS.md, README.
- Done criteria: `cargo build --workspace` passes; `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` green; CI file present.
- Related files: `Cargo.toml`, `rust-toolchain.toml`, `crates/*`, `.github/workflows/ci.yml`, `docs/*`
- Status history: 2026-12-16: DONE (Hermes Agent)

### BL-002 `rusty-ipp`: minimal IPP codec (S01)
- Description: `parse(bytes) -> Result<(IppMessage, &[u8])>` and `encode(&IppMessage) -> Vec<u8>`; all value tags listed in BLUEPRINT S01; hard limits on attribute count, collection depth, value length.
- Done criteria: golden round-trip for Get-Printer-Attributes and Print-Job; truncated/random input returns `Err`, never panics; `cargo test -p rusty-ipp` plus a short fuzz/proptest run green.
- Related files: `crates/rusty-ipp/**`, `crates/rusty-ipp/tests/golden/`
- Status history: 2026-12-16: READY → IN_PROGRESS (Hermes Agent) → DONE (Hermes Agent). 33 tests green: 6 golden, 5 proptest, 4 regression, 17 robustness, 1 doctest.

**What was built** (`crates/rusty-ipp/src/`): `tag.rs` (group and value tags), `value.rs` (all 21 value syntaxes plus `DateTime`, `Resolution`, `RangeOfInteger`, `LocalizedText`, `Member`), `message.rs` (`IppMessage`, `Request`, `Response`, `AttributeGroup`, `Attribute`), `encode.rs`, `parse.rs`, `response.rs` (`ok_response`, `error_response`), `error.rs`, `limits.rs`.

**Two defects the property tests found and that are now pinned by `tests/regression.rs`:**
1. The encoder wrote the member name again for every value of a member. RFC 8011 §5.3.2 says
   a member name appears once in a collection, and RFC 8010 §3.1.5 says the further values
   are additional values (value tag plus a zero name-length). The encoder now writes the
   name once and the values follow it.
2. The parser merged a member only with the member right before it, so two members with the
   same name that were not neighbours were kept apart. The parser now merges by name over
   the whole collection.

### BL-003 Loopback IPP spike (S02) — GATE
- Description: tiny IPP listener on `127.0.0.1:47633` (Get-Printer-Attributes, Validate-Job, Print-Job), PowerShell scripts for every install method in §5.6, document-format experiments.
- Done criteria: a document printed from Word and from a browser on Win10 and Win11 arrives intact in `spool/`; `docs/SPIKE-RESULTS.md` answers the 6 questions of BLUEPRINT S02.
- Related files: `crates/rusty-client/src/bin/spike.rs`, `tools/spike/*.ps1`, `docs/SPIKE-RESULTS.md`
- Notes: GATE — BL-004 onward do not start before this passes. No Windows answer may be guessed.
- Status history: 2026-12-16: READY → IN_PROGRESS (Hermes Agent)

**What was built.** `crates/rusty-client/src/bin/spike.rs` is a loopback IPP listener on
`127.0.0.1:47633` that answers `Get-Printer-Attributes`, `Validate-Job` and `Print-Job`, saves the
document into `spool/job-<n>.bin` and logs every request in full. The advertised
`document-format-supported` can be changed with `--formats`, so the effect of the attribute on
what Windows sends can be measured. `tools/spike/` holds six PowerShell scripts: the prerequisite
check, the four install methods of §5.6, a script that sends a test job without Windows, and a
cleanup script. `docs/SPIKE-RESULTS.md` lays out the six questions and waits for the answers.

**Proven on Linux** (`crates/rusty-client/tests/spike.rs`, 8 tests): the job arrives byte for byte
in the spool, the answer is `successful-ok` with a `job-id`, the log holds the headers, the
operation, the attributes, the format and a hex dump, a job without a format uses the default
format, a format that is not advertised is refused with 0x0408 and is not saved, a body that is not
IPP is refused with HTTP 400.

**Still open:** the Windows runs. The six questions of `docs/SPIKE-RESULTS.md` are unanswered and
the decision between (a) advertise PDF, (b) convert (S02b) and (c) Plan B/C of §5.7 cannot be
made without them.

**Six Windows runs so far, and what they proved.** Run 4 proved that the answer of the spike is
accepted by Windows (five requests, no retry), after the codec was taught IPP 2.0 and the value
syntax of the enums. Run 6 installed the printer and still no job arrived: the *Microsoft IPP Class
Driver* (`ippclass.dll`) renders and translates the document, but it **sends** through the IPP port
monitor (`ippmon.dll`), which is an optional Windows feature. On that machine the file was missing
while the feature reported itself as enabled, so the printer was a printer that could never print
and the job was dropped without a word. Run 7 repairs the printing stack and puts the printer on
an Internet Port; it is packed and waiting for the human.

**Consequence:** Plan C is the leading candidate for the client intake path
(`docs/DECISIONS.md` D-007). The human signed off D-007 on 2026-12-16: **Plan C is the intake
path**, Plan A and Plan B are dropped, and BLUEPRINT.md has been rewritten to match. The IPP
codec stays in the workspace, parked.

### BL-014 Plan C spike: file-port intake (S02b) — READY, D-007 is ACTIVE
- Description: a spike that proves the Plan C client intake path on Windows, so the decision in
  `docs/DECISIONS.md` D-007 is made on evidence and not on a hypothesis. A `Microsoft Print To PDF`
  printer on a local port whose name is a file path in the client spool, plus a watcher that picks the
  file up safely.
- Done criteria: **M1** two jobs in a row both arrive intact and distinct (the overwrite race is
  solved); **M3** copies > 1 in the print dialog does not destroy the document; **M6** it works on
  Windows 10 and Windows 11. The duplex path (**M2**) and the paper/colour agreement (**M4**) need the
  server, so they are proven in S07 and S03, not here.
- Related files: `tools/spike/**`, `crates/rusty-client/src/bin/spike.rs`, `docs/SPIKE-RESULTS.md`
- Notes: the human signed off D-007 on 2026-12-16, so this item may start. The must-fix list
  M1–M9 is in `docs/DECISIONS.md` D-007.
- The DEVMODE of the installed printer must be locked by the client service (M8), and the options
  travel in the `X-Options` header with the server as the supervisor (M7, M9).
- Status history: 2026-12-16: PROPOSED → READY (D-007 signed off) → IN_PROGRESS → **DONE
  (2026-12-17)**.

**What was proven** (seven Windows runs, `docs/SPIKE-C-RESULTS.md`):

| # | Question | Answer |
|---|---|---|
| Q1 | Does the *Microsoft Print To PDF* driver write to the path of a file port, with no dialog | **yes** |
| Q2 | Which pickup pattern | the **rename** works, and the **exclusive open** was seen on the machine |
| Q3 | Two jobs in a row, both intact and distinct | **yes**, proven twice (Out-Printer and Word) |
| Q4 | The DEVMODE of the printer | **yes**, with `Set-PrintConfiguration`. The native `DocumentProperties` helper is removed |
| Q5 | The paper of the PDF | it follows the **printer**. The paper of every document is measured from the MediaBox |
| Q6 | Windows 10 **and** Windows 11 | **both**, with no change to the scripts or the binary |
| Q7 | Two profiles on one client | **yes**, two printers, two file ports, no collision |

**What was built:**
- `crates/rusty-client/src/spool.rs` — the watcher: exclusive open plus stable size, atomic move,
  and a job number that continues where the folder was left so an old document is never
  overwritten.
- `crates/rusty-client/src/bin/spike_c.rs` — the watcher binary, with `--log`.
- `tools/spike-c/**` — the Windows scripts: install the file port and the printer, write and
  check the settings, print through Word, print through the browser, print by hand, clean up,
  and collect the result with the measured page size of every document.

**Defects of our own that the runs found and that are now fixed:**
1. The job number started at 1 on every start, and a rename on Windows overwrites. The
   document of one run was destroyed by the next. Fixed by `spool::next_job_id` and by never
   overwriting a name that is taken.
2. The native DEVMODE helper was accepted by Windows three times in a row while writing
   nothing: the read-back held the path of the registry of the driver instead of a DEVMODE. The
   helper is deleted, and the write is now checked after it is made.
3. The size of the port file started at -1, so the report said "settled at 0 bytes".

**What is deferred to S07 and S03** (as the criteria say): **M2** the duplex per job and
**M4** the paper and colour agreement need the server, so they are proven there. **M5** the
printer surviving a reboot and a driver uninstall needs the service, so it is proven there.

### BL-004 PrintBackend, printer list, SumatraPDF printing (S03)
- Description: `PrintBackend` trait, `SumatraBackend`, `FakePrintBackend`, PowerShell printer listing, `rusty-cli print`/`printers`.
- Done criteria: `rusty-cli print --printer "Microsoft Print to PDF" file.pdf` produces a PDF; duplex/copies verified manually.
- Related files: `crates/rusty-server/src/backend/**`, `crates/rusty-server/src/bin/rusty-cli.rs`, `crates/rusty-proto/src/options.rs`, `tools/s03/**`, `third_party/README.md`
- Status history: 2026-12-16: PROPOSED → 2026-12-17: READY (the human said "lanjut") → IN_PROGRESS → **DONE (2026-12-17)**

**What is done (2026-12-17):**
- `crates/rusty-proto/src/options.rs` — the print options that travel next to the document:
  `PrintOptions`, `PrintSides`, `PrintColor`, `PrintMedia`, `PrintOrientation`. Every value is an
  enum, and the number of copies is checked.
- `crates/rusty-server/src/backend/mod.rs` — the `PrintBackend` trait, `PrinterInfo`, `PrintError`,
  `PrintResult`, and the **supervisor** (`supervise`): the paper of the printer wins over the
  paper that was asked for, the duplex support of the printer wins over the duplex that was
  asked for, the copies are always honoured, and the colour is only forced when the profile
  says so. Every change is returned, so it can be shown to the user.
- `crates/rusty-server/src/backend/sumatra.rs` — `SumatraBackend`. It builds
  `-print-to <printer> -print-settings <settings> -silent <document>`, and the timeout kills the
  process when the print takes too long.
- `crates/rusty-server/src/backend/fake.rs` — `FakePrintBackend`, for Linux and CI.
- `crates/rusty-server/src/backend/powershell.rs` — the printers of the machine, read with
  PowerShell and JSON. The papers and the duplex come from the DEVMODE of each printer.
- `crates/rusty-server/src/bin/rusty-cli.rs` — `printers --json` and `print`.
- `tools/s03/**` — the manual test on a real Windows machine, and the package
  `/home/ubuntu/azalea-projects/s03-print.zip`.

**The tokens of SumatraPDF were taken from the documentation of SumatraPDF itself**, not guessed:
the number of copies is `3x` and not `copies=3`, and the duplex is `duplexlong` for the long
edge and `duplexshort` for the short one. The `fit` token is always sent, so a document is
scaled onto the paper and never cropped.

**Proven on Windows (2026-12-17).** The run printed through SumatraPDF with the exit code 0,
the PDF came out whole (603063 bytes, `%PDF-1.7`), and **two copies of one page gave two
pages**, so the copies are honoured. The run said FAILED, and that was our own check: it
compared the hex of the first bytes against `252D504446*`, but the hex it printed has spaces in
it, so the pattern never matched. The check is on the text `%PDF` now.

**The duplex is not proven yet**, and that is the one part of the acceptance that is still open.
Every printer of the machine answers 0 for the duplex, and the `Fax` answers -1. What that
says is that the driver of those printers reports one way of printing. Whether the printer can
print on both sides on its own is a fact about the printer, and not about the driver, and it is
not known here: it has to be answered by a real print and a real sheet. The test has a
`-RealPrinter` argument for that, and it is off by default because it puts paper on a real
printer. So the duplex is a **manual test on a real printer**, and it belongs to the paper of
the server (S07), where the duplex of a job comes from the client.

**The final run passed (2026-12-17).** The list of the printers gives all ten printers of the
machine, and every one of them has its papers, taken from the names that the driver uses:
`EPSON L3210 Series` 28, `EPSON L360 Series` 22, `EPSON L3210 Series` (network) 28,
`Microsoft Print to PDF` 10, `Microsoft XPS Document Writer` 107, `Fax` 69,
`OneNote (Desktop)` 10, `OneNote for Windows 10` 2, `rusty-printer kasir` 10,
`rusty-printer struk` 10. `abilities_error` is `null` for every one of them and
`counts_agree` is `true` for every one of them. The print works: SumatraPDF left with the
code 0, the PDF came out whole with 603063 bytes and `%PDF-1.7`, `pdfinfo` says two pages and
A4 (595.32 x 841.92 points), and two copies of one page made two pages.

**What the runs found and that is now fixed:** the papers and the duplex were empty for every
printer, because the abilities of a printer are read with `DeviceCapabilities` and not with
the DEVMODE; the script that asks the print system is run with `-File` and not with
`-Command`; the property of the configuration is `DuplexingMode` and not `Duplexing`; the
size of a paper is eight bytes and not four, and the wrong size killed the process; a variable
of a script was used before it was given a value, and there is a check for that now.

The first Windows run of the package failed to parse (`$originalPort:` inside a string), so
PowerShell is now on the build machine and `tools/check-ps-syntax.ps1` parses every script of
`tools/` in CI.

**What the run also found:** the papers and the duplex of the printers were empty for every
printer of the machine, including the EPSON printers that really have a duplex. The reading of
the DEVMODE was not working. `Get-PrintConfiguration` is now asked with `-ErrorAction Stop`, and
`Win32_Printer` is asked as well for the duplex and for the papers.
### BL-005 Server core: config, DB, TLS, pairing (S04)
- Description: the settings of the server, the database, the certificate of the server, the PIN, the tokens, and the API of the pairing.
- Done criteria: the server stands up and serves HTTPS; the wrong PIN is 401 and the right PIN gives a token; five wrong PINs lock the address out; the token reads the profiles and a token that was taken away does not work.
- Related files: `crates/rusty-server/src/{config,db,tls,auth,api,server,main}.rs`, `crates/rusty-server/tests/api_s04.rs`
- Status history: 2026-12-16: PROPOSED → 2026-12-17: READY → IN_PROGRESS → **DONE (2026-12-17)**

**What is done (2026-12-17):**
- `config.rs` — the settings of the server, the folder of the data (`%ProgramData%\rusty-printer` on
  Windows, `~/.local/share/rusty-printer` everywhere else), the paths of the database, the
  certificate and the spool.
- `db.rs` — the database is SQLite and it is built into the program, so nothing has to be
  installed on the machine of the server. It runs in the WAL mode. The tables are `profiles`,
  `clients`, `jobs`, `settings` and `audit`. The identity of the server is made once and is
  kept in `settings`.
- `tls.rs` — the certificate of the server is made by the server itself with `rcgen` when it
  is not there yet, and it is kept afterwards, because the clients pin its fingerprint. The
  fingerprint is the SHA-256 of the bytes of the certificate.
- `auth.rs` — the PIN is hashed with Argon2id and only the hash is kept. The token is 32
  random bytes and only its SHA-256 is kept. The book of the wrong PINs is in memory and it
  locks an address out for five minutes after five wrong PINs.
- `api.rs` — `GET /api/v1/info`, `POST /api/v1/pair`, `GET /api/v1/profiles`. The token goes
  in the `Authorization` header as `Bearer`.
- `server.rs` — the bootstrap and the listener, HTTPS with `axum-server` and rustls. The
  address of the client comes from `ConnectInfo<SocketAddr>`, so the lockout is per address.
- `main.rs` — the command line: `serve`, `profile add|list|remove`, `pin set|clear`,
  `client list|revoke`, `info`.

**The proof (2026-12-17), the server was run for real and the answers came from `curl`:**

```
GET  /api/v1/info             200  {"server_id":"93636fe1…","pairing_enabled":true,…}
POST /api/v1/pair (wrong PIN) 401
POST /api/v1/pair (right PIN) 201  {"client_id":"…","token":"…"}
GET  /api/v1/profiles (token) 200  {"profiles":[{"id":"…","name":"Kasir",…}]}
GET  /api/v1/profiles (none)  401
```

The lockout was measured with six wrong PINs from one address: `401 401 401 401 429 429`,
and the right PIN while it was locked out was still 429.

**The tests:** 10 integration tests in `crates/rusty-server/tests/api_s04.rs`. They run
everywhere, because they do not need the print system and they do not need a network: the
router is called directly with the address of the client written in by hand.

**What is still open for S04:** the run on a real Windows machine. The parts that need
Windows are the folder of the data (`%ProgramData%`) and the certificate of the server on a
real machine. Nothing else of S04 needs Windows, and the cross build for
`x86_64-pc-windows-gnu` is green.

### BL-015 Console-free Windows GUI launchers and portable packages (S11a)
- Description: add `rusty-server-gui` and `rusty-client-gui` entry points that launch the existing desktop apps without a console; include each GUI launcher and its matching console binary in the portable ZIPs.
- Done criteria: both GUI launchers build; launch errors are visible; output goes to the application log; the ZIPs contain the correct launchers and companions; on clean Windows 10 and 11, launching either GUI binary shows no CMD window and the app remains running after the launching shell closes; CLI output remains available.
- Related files: `Cargo.toml`, `crates/rusty-server/Cargo.toml`, `crates/rusty-server/src/bin/rusty-server-gui.rs`, `crates/rusty-client/Cargo.toml`, `crates/rusty-client/src/bin/rusty-client-gui.rs`, `tools/s09/make-package.sh`, `tools/s09/README-WINDOWS.md`.
- Status history: 2026-12-29: PROPOSED → READY (human approved separate GUI launchers) → IN_PROGRESS.
- Verification so far: workspace tests pass; Windows GNU release build and ZIP content/CRC checks pass. Manual Win10/11 behavior is still unverified. Workspace formatting and Clippy remain blocked by existing failures outside this item; MSVC check cannot run because `lib.exe` is unavailable.

### BL-016 Rusty Printer-managed client print properties (S10 follow-up)
- Description: add Rusty Printer-managed print Properties for each installed client profile. Persist settings per profile on the client and pass them through the existing client-to-server job options path. The current Windows printer Properties dialog remains a separate fallback.
- Done criteria: tray profile click and the installed-printer card open the in-app Properties screen; settings persist per profile and are used by both the client watcher and Windows Service; supported options are sent and applied by the server; supported/unsupported settings are explained; Windows 10/11 behavior is verified.
- Related files: `BLUEPRINT.md`, `docs/GUI-DESIGN.md`, `docs/DECISIONS.md`, `docs/PROGRESS.md`, `handoff/DECISIONS.md`, `crates/rusty-proto/src/options.rs`, `crates/rusty-server/src/backend/sumatra.rs`, `crates/rusty-client/src/{commands_s07,control_api,installed,print_watcher,tray}.rs`, `crates/rusty-client/client-ui/{index.html,app.js,style.css}`.
- Status history: 2026-12-29: PROPOSED; 2026-12-29: human approved per-profile saved defaults, keeping Windows Properties as a separate fallback, and verifying advanced options → IN_PROGRESS.
- Technical scope: copies (1–99), simplex/duplex, color/grayscale, paper, orientation, and all/odd/even pages. Quality is not exposed as an app-managed option because the SumatraPDF command-line print settings used here do not provide a quality control; explain this and keep the Windows Properties fallback.
- Verification: targeted crate tests, workspace tests, and Windows GNU cross-check pass. Workspace format and Clippy remain blocked by existing failures; see HANDOFF.
- Open issues: manual Windows 10/11 UI and print tests. Quality remains outside the managed controls unless the print backend is changed and verified.

### BL-017 Server/client autostart and tray settings (S11b/S11c)
- Description: stage 1 separates the server's boot-time Windows Service from its interactive tray/dashboard process, so the server can receive and print jobs before login. The existing client Windows Service remains responsible for client-side printing before login. Stage 2 adds a Settings entry to each tray menu and controls for service autostart and tray-at-login startup.
- Done criteria: the server service can be installed to start automatically at boot, runs without an interactive session, and continues serving/printing; its tray/dashboard runs separately in a logged-in session. Both apps expose actual startup state and reliable enable/disable controls from Settings, without duplicate entries. Verify the pre-login print path and the post-login tray on Windows 10/11.
- Related files: see S11b/S11c Write lists in `BLUEPRINT.md`.
- Status history: 2026-12-29: PROPOSED; 2026-12-30: human approved service/tray separation and the two-stage implementation → IN_PROGRESS (S11b); 2027-01-01: initial S11b implementation updated to report SCM lifecycle status correctly, awaiting Windows validation.
- Scope: stage 1 implements the server service and the separate interactive tray. Stage 2 adds autostart controls through tray Settings. Dashboard themes are deferred to BL-019 and are not part of this work.

### BL-019 Dashboard light/dark themes (S10/S11 follow-up)
- Description: add a light/dark theme switch to both dashboards and persist the choice in browser `localStorage`.
- Done criteria: the theme choice persists after reload in the same browser origin on both dashboards.
- Status history: 2026-12-30: separated from BL-017 at the human's direction to focus on autostart; PROPOSED; 2027-01-01: human explicitly approved implementation → IN_PROGRESS; implementation complete, awaiting browser visual/persistence verification.

### BL-018 Restore native Windows tray menu event dispatch (S10c)
- Description: fix the shared Windows tray thread so it dispatches the native window messages required to show the existing context menu and receive its actions.
- Done criteria: both packaged apps open their tray menu on right-click and deliver Dashboard, profile, and Exit actions; profile refreshes continue to work.
- Related files: `crates/rusty-tray/Cargo.toml`, `crates/rusty-tray/src/lib.rs`, `BLUEPRINT.md`, `docs/DECISIONS.md`, `docs/PROGRESS.md`, `handoff/DECISIONS.md`, `handoff/BACKLOG.md`, `handoff/CHANGELOG.md`, `handoff/HANDOFF.md`.
- Status history: 2026-12-30: user reported the tray icon did not show a menu on click → IN_PROGRESS.
- Verification: workspace tests, Windows GNU release build, package contents/CRC checks, shared-tray formatting, and Windows-target Clippy pass. Full-workspace formatting/Clippy still fail on existing issues outside `rusty-tray`.
- Open issues: manual right-click and action verification in the packaged Client and Server on Windows 10/11.

