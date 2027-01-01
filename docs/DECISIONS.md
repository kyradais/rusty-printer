# DECISIONS

Technical decisions for rusty-printer. Newest first. Never deleted — superseded decisions are
marked `SUPERSEDED by D-xxx`. The BLUEPRINT §4 table is the source; this file records the
reasoning and the answers the human gave.

## D-015 Persist dashboard theme per browser origin
- Date: 2027-01-01 | By: human + Copilot SDK | Status: ACTIVE
- Context: the human approved the previously proposed light/dark theme for both dashboards.
- Decision: expose an accessible light/dark switch on both pages and store the selection in
  browser `localStorage` for that dashboard's origin. Use the existing dark appearance when
  there is no recognized saved value. Apply the setting before rendering where possible, and
  report storage errors without preventing dashboard operation.
- Rejected alternatives: a server-side preference would mix presentation into print/service
  configuration and would not follow the requested browser-local behavior; adding a UI
  framework or dependency is unnecessary.
- Impact: BL-019 changes only HTML/CSS/JavaScript presentation; the server API, client control
  API, database, and Windows Services remain unchanged.

## D-014 The server print backend runs as a Windows Service
- Date: 2026-12-30 | By: human + Copilot SDK | Status: ACTIVE
- Context: the human needs the Server to accept and print jobs after machine boot even when no user has logged in. Windows Startup Apps only runs after sign-in, and a Windows Service cannot display a tray icon in the interactive desktop.
- Decision: run the Server API, queue, and print workers as an automatic Windows Service. Run the dashboard and tray as a separate process in the logged-in user's session. The existing Client Windows Service continues to handle printing before login; tray icons appear after login.
- Rejected alternatives: start the entire desktop application through Startup Apps (printing would not be available before login); show the tray from a service (services run outside the interactive desktop).
- Impact: the network protocol, database schema, and job flow remain unchanged. The Server service must be tested with the machine's installed printer and service identity. BL-017/S11b implements the service/tray separation; S11c adds Settings controls for service-at-boot and tray-at-login startup.

## D-013 Pump the native Windows tray window messages
- Date: 2026-12-30 | By: Copilot SDK | Status: ACTIVE
- Context: the shared tray created a native Windows notification-area window, but its worker thread waited only on Rust channels. Windows therefore never dispatched the window messages that show the context menu and report menu selections.
- Decision: pump Windows messages on the same thread that creates `tray-icon`; install an initial menu during icon construction. Keep processing menu refreshes and existing tray actions on that thread.
- Rejected alternative: add a GUI framework/event loop solely for the tray, which is unnecessary for this hidden-window message pump.
- Impact: `rusty-tray` directly uses the already-locked `windows-sys` API under `cfg(windows)` for `PeekMessageW`, `TranslateMessage`, and `DispatchMessageW`. Both Server and Client use the shared fix.

## D-012 Client-managed print Properties are persistent per-profile defaults
- Date: 2026-12-29 | By: human + Copilot SDK | Status: ACTIVE
- Context: clicking a client tray profile currently opens the Windows printer Properties dialog. The user wants settings managed in Rusty Printer and sent to the server with each job.
- Decision: persist Rusty Printer-managed options as defaults for each installed client profile. The client tray/profile card opens an in-app Properties editor; retain the Windows printer Properties dialog as a separate fallback. Support only options the server backend can apply and report. Include all/odd/even page selection; do not expose print quality because the SumatraPDF 3.6.1 command-line settings used by the server do not provide a quality control.
- Rejected alternatives: per-job options UI is deferred; removing the Windows dialog would remove the existing fallback.
- Impact: BL-016/S10b adds local per-profile option storage, updates both client watchers and the shared wire options, and extends the Sumatra settings builder. Quality needs a different, verified print backend before it can be managed by the application.

## D-011 Separate GUI launchers; keep the CLI binaries
- Date: 2026-12-29 | By: human + Copilot SDK | Status: ACTIVE
- Context: opening the existing console binaries for the desktop experience leaves a CMD window attached to the long-running server/client process. Closing that shell can stop the app.
- Decision: add separate Windows GUI-subsystem launcher binaries for the server and client desktop experiences. They start the existing console binaries without a console and redirect output to the application's log. A native Windows error dialog reports launch failures. Keep the existing binaries as console CLIs. Keep the client Windows Service separate. Portable ZIP packages include each GUI launcher and its matching console binary.
- Rejected alternatives:
  - Change the existing binaries to GUI subsystem — their CLI commands would lose normal console output.
  - Hide the console only through installer launch settings — direct launches would still show a console and the process would remain tied to that shell.
- Impact: BL-015/S11a adds the two launcher binaries and updates the portable ZIP builder. `windows-sys` is used on Windows for the launch-failure dialog (the client already depends on it; the server adds a target-specific use). S11 installer/autostart will use the launchers for desktop startup.

## D-010 The PIN is per profile, and the dashboard is plain HTML in the binary
- Date: 2026-12-28 | By: Hermes Agent | Status: ACTIVE
- Context: the human asked for a dashboard of the server and of the client, with a tray, and
  with the PIN asked when a profile is installed. The design is in `docs/GUI-DESIGN.md`.
- Decision: the PIN belongs to the profile. The `profiles` table gets a `pin_hash` column, and
  the PIN of the server stays in `settings` so an old client keeps working, but nothing asks
  for it any more. The dashboard of both programs is plain HTML and CSS written by hand, in
  the binary, with no build step and no framework. The tray is native, because the icon in
  the notification area of Windows has to be one.
- Rejected alternatives:
  - A PIN of the server, as it is now — the human said no: the PIN is asked when the profile
    is installed, so the PIN belongs to the profile.
  - A framework of the front end (React, Vue, Svelte) — it wants a build step and a
    `node_modules` folder, and the BLUEPRINT says no build step. The page is three files.
  - One program that is the server and the client at the same time — the server is on the
    machine with the printers and the client is on the machine that prints. They are two
    packages.
- Impact: `crates/rusty-server` gets `admin_api.rs` and `tray.rs` and the admin UI files,
  `crates/rusty-client` gets the same on its side. The database of the server gets the
  `pin_hash` column and a unique index on the name of a profile and on its printer.

## D-008 The Windows service of the client is registered with the API of Windows
- Date: 2026-12-24 | By: Hermes Agent | Status: ACTIVE
- Context: S07 has to run the client as a Windows Service that starts by itself when the machine
  starts (BLUEPRINT §5.6, `service install|uninstall|run`). The service has to be registered with
  the Service Control Manager of Windows.
- Decision: the registration is done with the API of Windows directly, through the crate
  `windows-sys` 0.61 with the features `Win32_Foundation` and `Win32_System_Services`. The
  dependency is only for the target `cfg(windows)`, so the build on Linux and on macOS does not
  carry it.
- Rejected alternatives:
  - `sc.exe create` from a command line — the path of the program has to be put between
    quotes, and a quote in the path breaks it. The API has no such problem.
  - The PowerShell cmdlets `New-Service` and `Remove-Service` — they are not on every machine
    in the same shape, and they are a second way of speaking to the same service manager.
  - The crate `windows` (the big one) — it carries far more than the six functions that are
    needed here.
- Impact: `crates/rusty-client/Cargo.toml` gains one target-specific dependency. The
  installation of the service needs the rights of an administrator, and the service itself runs
  as the local system.

## D-009 The data of the client lives in `%ProgramData%\RustyPrinter\client\`
- Date: 2026-12-24 | By: Hermes Agent | Status: ACTIVE
- Context: BLUEPRINT §4 (conventions) and §5.6 (the printer installation) both say that the data
  of the client is in `%ProgramData%\RustyPrinter\client\`, with `client.json`, `spool\` and
  `logs\` in it. The code of S07 had drifted to `%ProgramData%\rusty-printer\`, and the
  configuration file was one folder above the spool.
- Decision: the code follows the blueprint. The folder of the client is
  `%ProgramData%\RustyPrinter\client\`, and the configuration of the client is
  `%ProgramData%\RustyPrinter\client\client.toml`, next to `client.json` and to `spool\`.
- Rejected alternatives:
  - `%ProgramData%\rusty-printer\` — the blueprint says `RustyPrinter`, and the spool of §5.6
    is written as `C:\ProgramData\RustyPrinter\client\spool\<local_id>.pdf`.
  - One file in `%ProgramData%\RustyPrinter\client.toml` — the spool and the list of the
    printers belong with the configuration, not in the folder above it.
- Impact: `crates/rusty-client/src/config.rs` and `crates/rusty-client/src/installed.rs`. The
  paths on Linux and on macOS keep their own shape, because the program data of Windows is the
  only thing that is written down here.

## D-007 The client intake path is Plan C: the local file drop (ACTIVE)
- Date: 2026-12-16 | By: human + Hermes Agent | Status: **ACTIVE** — signed off by the human on 2026-12-16 ("kakak putuskan untuk tinggalkan IPP, dan beralih ke Plan C yang lebih futureproof"). BLUEPRINT §1, §3.1, §3.2, §3.3, §4, §5.1, §5.4, §5.5, §5.6, §5.7, D3 and S07 are rewritten to match.
- Context: S02 (BL-003) is stuck at its gate. Six Windows runs proved that the *Microsoft IPP Class
  Driver* (`ippclass.dll`) renders and translates a document, but it sends it through the **IPP port
  monitor** (`ippmon.dll`), which is an optional Windows feature. On the machine of run 6 that file
  was **missing** while the feature reported `Enabled`, so the printer was installed, the print
  dialog reported success, and the spooler threw the job away without a word. The proof of the run
  ("Windows sent a Get-Printer-Attributes") was never a proof that a job can be sent.
- Decision (proposed): the client intake path becomes **Plan C** of BLUEPRINT §5.7 — the
  *Microsoft Print To PDF* driver on a local port whose name is a file path in the client spool,
  watched by the client service. Plan C needs no optional Windows feature, so it survives a Windows
  update that removes the Internet Printing Client.
- Rejected alternatives:
  - **Plan A (IPP loopback)** stays as the reference design, not the shipping path. Its codec
    (`crates/rusty-ipp`) is done and green, but the path depends on `ippmon.dll`.
  - **Plan B (PostScript)** is rejected outright: BLUEPRINT §5.7 calls it heavy and avoid-if-possible,
    and it adds a PS→PDF converter on top of a driver that is rare on modern Windows 11.
- Impact if it is signed off: BLUEPRINT §1, §3.1, §3.3, §5.5, §5.6, D3 and the S07 step all change;
  `crates/rusty-ipp` leaves the v1 scope (its 33 tests are not wasted, they are parked); port 47633
  is no longer used for intake. **Until the human signs this off, BLUEPRINT stays as it is and
  BL-003 keeps running.**

### The three questions the human raised, and the answers

1. **Does the custom printer still show up in Devices and Printers on the client?**
   **Yes.** `Add-Printer` creates a real local printer, so it appears in Printers & scanners
   (Windows 11) / Devices and Printers (Windows 10) and in the printer dropdown of every app.
   What changes is the driver: `Microsoft Print To PDF` instead of `Microsoft IPP Class Driver`.
   Consequences the client service must handle: the user can delete the printer (the service
   reinstalls it), the user can uninstall the *Print To PDF* driver (the service reinstalls it),
   and *Print Test Page* becomes a free self-test — the PDF lands in the spool and is uploaded.
   The driver label can mislead a user into expecting paper, so the tray (S10) has to say plainly
   what the printer is.

2. **The file overwrite problem.** The port is one fixed path, so every job overwrites the last.
   If a second job lands before the service has copied the first one, the document is lost — which
   breaks BLUEPRINT §5.4 ("Never lose a job silently"). Fixes that must be in Plan C:
   - The service copies the file to `spool/job-<id>.pdf` **before** the next job can arrive.
   - "The file is finished" is detected by opening it with `FileShare.None`: the spooler holds a
     handle while it writes, so an exclusive open fails with an IOException until the write is done.
     Pair that with "the size did not change for N ms" as a second lock.
   - If the driver writes to a temporary file and renames it, the pickup is a **rename** of
     `out.pdf` to `job-<id>.pdf`; NTFS allows renaming a file that is open, and the renamed path
     can no longer be overwritten by the next job. **Which of the two patterns the driver uses is
     UNVERIFIED and must be measured in the Plan C spike.**
   - A hard fallback: N file ports (`out0.pdf`…`outN-1.pdf`) rotated. That puts N entries in Devices
     and Printers, which is ugly, so it is the fallback, not the default.

3. **The per-job duplex that is lost.** The user's idea is to put a duplex checkbox in the client
   tray. That works, and it costs nothing on the server:
   - Duplex is a property of *printing*, not of the document. A PDF has no duplex field, so once
     the driver has written the PDF the information is gone — but the client service still holds
     the job, so it can attach the setting.
   - The client service reads the setting and sends it in the `X-Options` header
     (BLUEPRINT §5.1 already carries `copies, sides, media, color, orientation`). The server already
     maps `sides` to SumatraPDF's `duplex` (BLUEPRINT §5.4). **No server change is needed.**
   - Copies move the same way, which also removes the "copies > 1 overwrites the file" defect: the
     client always writes one copy, the server prints N times.
   - What genuinely stays lost: **scaling / fit-to-page**, and **paper size, colour and orientation
     are baked into the client PDF**. The server has to override the paper size (`paper=A4`) and the
     client and the server must agree on colour. The tray therefore has to show the capabilities of
     the *server* printer (from `GET /profiles`), or the client shows a print dialog that silently
     disagrees with the real printer.
   - The setting is global per printer, not per job. The service attaches it when the job enters
     the spool, not at upload time, to keep the window small — the race is not zero.

### How the print options travel (the human's idea, accepted)

The human's proposal: **the options travel separately from the PDF, and the server assembles them
into the print command.** This is already the shape of the design, so nothing has to be redesigned:

- BLUEPRINT §5.1 already defines `POST /api/v1/profiles/<id>/jobs` with the header `X-Options`
  (JSON: `copies, sides, media, color, orientation`).
- BLUEPRINT §5.4 already maps `sides` to the SumatraPDF `duplex` setting.

So the client sends:

```json
{ "sides": "duplex", "copies": 2, "color": "monochrome",
  "media": "A4", "orientation": "portrait" }
```

and the server turns it into the SumatraPDF command. What the discussion added is the **precedence**
and the **feedback loop**:

- **The server is the supervisor.** The client may ask; the server decides and reports back.
  - The server printer has A4 and the client asks for Letter → the server wins (A4).
  - The client asks for duplex and the server printer cannot do duplex → the server wins (simplex)
    and says so.
  - The client asks for 5 copies → the server honours it; there is no physical limit.
- **The answer comes back.** The server returns the settings it actually used in
  `X-Applied-Options`, so the client (and the tray) can tell the user what really happened. Without
  this the client shows a print dialog that silently disagrees with the real printer.
- **The client locks the DEVMODE.** The client service sets the default DEVMODE of the printer it
  installed (paper, orientation, colour), so the PDF the driver writes matches the server printer by
  default and `X-Options` only carries the per-job correction. Reading the DEVMODE *per job* out of
  the spooler would catch the choices the user made in the Windows print dialog, but that route is
  **UNVERIFIED** and is left to the spike.
- **Paper size, orientation and colour are baked into the client PDF.** The server recovers them by
  overriding them, not by reading them back out of the PDF: `paper=A4` and `paperkind=9` for the
  size, the orientation from the DEVMODE, `monochrome`/`color` from the setting. The PDF is a
  picture of the page, not a set of print instructions, so a mismatch is a scale, not a crop, as
  long as the server overrides.
  - The paper is sent as the name **and** as the number of the `DMPAPER_*` list of Windows. The
    name alone is not enough: SumatraPDF takes it only when it is exactly the name that the
    driver of the printer uses, and a driver can call the A4 "A4 210 x 297 mm". The number is
    the same on every machine. The number goes after the name, because SumatraPDF reads the
    list from left to right and the last one wins.
- **What cannot be recovered:** the user can no longer choose "scale to fit" or "2 pages per sheet"
  themselves. The server can guess a zoom, but the choice is gone. That is the only permanent loss
  besides the duplex that the tray checkbox now carries.

### One printer per profile (the human asked whether the profiles can be separate printers)

**Yes, and it already was the design.** A profile is one physical printer on the server, and a
client installs **one Windows printer per profile**. Two printers on the server means two profiles,
and a client that installs both gets two printers it can choose between.

The Plan C intake keeps that promise, and it needs one adjustment: the file port is **per profile**,
`<spool>\<profile_id>\out.pdf`, not one shared file. So:

- two profiles never share a file, and the watcher always knows which profile a document belongs to;
- two jobs for **different** profiles can never collide;
- two jobs for the **same** profile still collide, and §5.5 serialises them (M1);
- the name of each local printer defaults to `rusty-printer <profile name>` and the user may change
  it; it has to stay unique on the client, because Windows refuses two printers with one name;
- the DEVMODE of each installed printer is locked to the capabilities of **that** profile (M8).

### Must-fix list (the human asked for these to be fixed, not just noted)

| # | Item | How it is proven |
|---|---|---|
| M1 | The file overwrite race | **PROVEN 2026-12-17.** Two jobs in a row arrive intact and distinct, on Windows 10 and Windows 11 |
| M2 | Duplex per job | **still open, needs the server.** Tray checkbox → `X-Options.sides` → server prints duplex |
| M3 | Copies > 1 must not destroy a document | **PROVEN 2026-12-17.** The client forces copies = 1 in the printer DEVMODE; the server prints N copies |
| M4 | The client PDF and the server printer must agree on paper/colour | **still open, needs the server.** The tray shows the server capabilities; the server overrides the paper size |
| M5 | The custom printer survives a reboot, a driver uninstall and a user deleting it | **still open, needs the service.** The service checks `Get-Printer` on start and reinstalls what is missing |
| M6 | Plan C works on Windows 10 **and** Windows 11 | **PROVEN 2026-12-17.** Windows 10 build 19045 and Windows 11 build 26300, with the same scripts and the same binary |
| M7 | The server returns the settings it really used (`X-Applied-Options`) | **still open, needs the server.** The client shows the final paper, colour and duplex, so the print dialog never lies |
| M8 | The client service locks the DEVMODE of the printer it installed | **PROVEN 2026-12-17.** `Set-PrintConfiguration` writes it, `Get-PrintConfiguration` reads back `paper='A4'`, and the paper of the PDF follows it. The native `DocumentProperties` call never worked and is removed |
| M9 | `X-Options` is validated strictly (enums only, positive counts, a size limit) | **still open, needs the server.** BLUEPRINT §0.11: network input is untrusted |
| M10 | One client printer per profile, each with its own folder and its own file port | **PROVEN 2026-12-17.** Two printers on one client, each on its own file port, no collision |

### What Plan C does not change

The whole server side: §5.1 API, §5.2 pairing and TLS, §5.3 data model, §5.4 queue and SumatraPDF,
§5.8 discovery, §5.9 control API, the tray and the admin UI. Only the five lines on the client that
decide how a job arrives change.

## D-001 Language: Rust
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: BLUEPRINT §4 D1 offers Rust (workspace) with a C#/.NET 8 fallback if Win32 work blocks progress.
- Decision: Rust, workspace with crates `rusty-proto`, `rusty-ipp`, `rusty-server`, `rusty-client`.
- Rejected alternatives: C#/.NET 8 — better Win32 interop, but no cross-platform dev/CI story and a
  worse fit for a pure-Rust IPP codec.
- Impact: the whole workspace is Rust; Windows-only code lives behind `#[cfg(windows)]` with
  cross-platform fakes.

## D-002 Project identity: new project, no reuse of rustility-printer
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: the earlier `rustility-printer` project (a different design: IPP/IPPS bridge for driverless
  clients) is abandoned. `rusty-printer` is a fresh project.
- Decision: `rusty-printer` starts from an empty repo. No code, no crates and no docs are copied from
  `rustility-printer`. BLUEPRINT.md is the only carried-over artifact.
- Rejected alternatives: copying the IPP codec or the spike harness — the crate names, the crate set and
  the architecture differ, so a copy would carry dead weight and mislead the next agent.
- Impact: the repo history starts here; `../rustility-printer` is out of scope for every agent.

## D-003 License: Apache-2.0
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: BLUEPRINT §4 D2 suggests Apache-2.0. SumatraPDF is GPLv3 but is invoked as a separate
  process, never linked, so it does not infect the license of this project.
- Decision: Apache-2.0 for the workspace. The `LICENSE` file holds the full text.
- Rejected alternatives: MIT — no specific reason, Apache-2.0 was already the proposal.
- Impact: `LICENSE` ships with the repo; every source file stays unlicensed-per-file (no header needed).

## D-004 Ports: 47631 / 47632 / 47633
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: BLUEPRINT §4 D3. The default IPP port 631 is not used.
- Decision: API 47631 (TCP), discovery 47632 (UDP), client control API 47633 (TCP). All configurable.
  (Changed 2026-12-16 with D-007: the client loopback IPP port is gone; 47633 is now the client
  control API.)
- Rejected alternatives: none.
- Impact: the constants live in `crates/rusty-proto`; the Windows scripts and the installer must use them.

## D-005 Server runs as a tray app in v1
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: BLUEPRINT §4 D4, backlog §7 item 2 (server as a Windows Service).
- Decision: v1 = tray app with autostart. Server-as-service stays in the post-v1 backlog.
- Rejected alternatives: Windows Service immediately — no admin model for v1.
- Impact: S09 (tray + admin UI) and S11 (installer) implement autostart, not a service registration.

## D-006 The client uses axum and tokio
- Date: 2026-12-16 | By: Hermes Agent | Status: ACTIVE
- Context: BLUEPRINT §4 names Rust with async HTTP as the stack. The S02 spike needs an HTTP
  listener that speaks HTTP/1.1 on the loopback interface.
- Decision: `rusty-client` depends on `axum` 0.8.9 (features `http1`, `tokio`) and `tokio` 1.53.4
  (features `macros`, `rt-multi-thread`, `fs`, `signal`). The IPP codec in `rusty-ipp` stays pure
  and dependency-free.
- Rejected alternatives: `hyper` directly — more boilerplate for the same result; a hand-rolled HTTP
  parser — the client must talk to a real Windows spooler later, so the HTTP layer has to be solid.
- Impact: `rusty-client` now carries these dependencies; `rusty-ipp` must not.
