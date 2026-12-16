# BLUEPRINT — rusty-printer

> Single source of truth for the project. Written for AI agents that build the project **one STEP per session**.
> Document language: English. Identifiers, code comments and commit messages: English.
> Project name: `rusty-printer`. Crate prefix: `rusty-`. Replaces the abandoned `rustility-printer` design.

---

## 0. Working rules for the agent (MANDATORY, read first)

1. First session: read §1–§5 once. Later sessions: read ONLY §0, §4 (Conventions), the parts of §5 the step references, and **the one STEP block** you were assigned.
2. Do **exactly one STEP per session**. Do not start the next step without an explicit instruction from the human.
3. Before writing code, read `docs/PROGRESS.md`, `docs/SPIKE-RESULTS.md` (if present) and the files listed under **Read**.
4. Only modify files listed under **Write**. Any change outside that list goes into `docs/PROGRESS.md` under "Deviations" with the reason.
5. When finished: run every command under **Verify**, tick the step in `docs/PROGRESS.md`, write a summary of at most 10 lines plus new decisions, then **stop**.
6. Do not refactor earlier steps unless a bug blocks the acceptance criteria. Record it in PROGRESS.md.
7. Items marked **[VERIFY]** are unconfirmed facts. Never guess: test them in the spike (S02) or ask the human, then record the result in `docs/SPIKE-RESULTS.md`.
8. If the agent environment is not Windows: implement and unit-test pure logic, make `cfg(windows)` code compile (`cargo check --target x86_64-pc-windows-msvc` or `-gnu`), then mark the step **"WAITING FOR MANUAL TEST"** and ask the human to run the manual tests and paste the results.
9. **Keep it simple.** Prefer calling an existing OS feature or a small external tool over writing unsafe Win32 code. If a step turns out to need more than one session, stop and propose a split instead of pushing on.
10. No new dependencies beyond §3 without recording the reason in `docs/DECISIONS.md`.
11. Network input is **untrusted**. Every parser returns `Err` on malformed input and never panics.
12. Never skip ahead: a milestone is finished only when its acceptance test passes on a real Windows machine.

---

## 1. Summary

**Goal:** let any Windows application print to a printer that is attached to another PC, with no vendor driver on the client.

**Two applications:**

- **rusty-server** — runs on the PC that has the real printers. The admin picks installed printers and turns each one into a **profile**. Clients pair with a PIN. The server owns the **job queue** and prints jobs with normal Windows printing, as if the server app itself were printing.
- **rusty-client** — runs on each user PC. It finds a server (LAN scan or IP), pairs with the PIN, lists the profiles, and **installs a local printer** (e.g. `rusty-printer Kasir`) in Windows. The user prints from any application to that printer. The client app receives the job, forwards it to the server, and shows queue notifications.

Both apps stay running in the background with a tray icon.

**Why this design:** the client never needs the vendor driver, and we control both ends of the network protocol, so there is no IPP-over-network compatibility problem, no AD integration and no certificate distribution. The only "standard" interface is a loopback IPP endpoint on the client machine.

**Non-goals (v1):** quotas/billing, follow-me printing, AD/LDAP, cross-subnet discovery, macOS/iOS/Android, Linux client (backlog §7), scanning, code signing.

---

## 2. Concepts & rules

- **Profile = exactly one physical printer.** One server can have many profiles (one per printer). There is no pool/failover logic.
- **Per-profile queue.** Each profile has its own FIFO queue and its own worker; one job at a time per profile. Jobs on printer A never block printer B.
- **Pairing:** the admin sets a PIN on the server (6 digits recommended). The PIN is asked **only when a client pairs**. A successful pairing returns a long random **token** that the client stores. Afterwards no PIN is needed.
- **One client can pair with several servers**; the client config is a list of servers from day one.
- **Local printer on the client:** one Windows printer per installed profile, named by the user (default `rusty-printer <profile name>`).
- **Queue lives in rusty-printer**, not in the Windows spooler. The server hands the real spooler one job at a time, so the Windows spooler is almost always empty.

---

## 3. Architecture

### 3.1 Topology

```
 USER PC (Windows 10/11)                                   SERVER PC
 ┌──────────────────────────────────────┐                  ┌─────────────────────────────────────┐
 │ any app ─► "rusty-printer Kasir"     │                  │ rusty-server (tray + web admin UI)  │
 │            (Microsoft IPP Class Drv) │                  │  ├─ HTTPS API  (pair, profiles, jobs)│
 │                 │ IPP, 127.0.0.1     │   HTTPS + token  │  ├─ SQLite: profiles/clients/jobs   │
 │                 ▼                    │ ───────────────► │  ├─ queue + 1 worker per profile    │
 │ rusty-client service (LocalSystem)   │ ◄── SSE events ─ │  └─ PrintBackend ─► SumatraPDF      │
 │  ├─ loopback IPP listener            │                  │                     │               │
 │  ├─ uploader + retry                 │                  │          Windows spooler + vendor   │
 │  ├─ printer install (PowerShell)     │                  │          driver ──► real printer    │
 │  └─ local control API 127.0.0.1      │                  └─────────────────────────────────────┘
 │ rusty-client tray (user session)     │
 │  └─ UI: discover/pair/choose, toasts │
 └──────────────────────────────────────┘
```

### 3.2 Components

| Folder | Responsibility | OS |
|---|---|---|
| `crates/rusty-proto` | Shared types: API DTOs, job states, error codes, constants. | any |
| `crates/rusty-ipp` | Minimal IPP encode/decode (RFC 8010), only what the loopback endpoint needs. Pure, no I/O. | any |
| `crates/rusty-server` | Server binary: config, SQLite, HTTPS API, queue/workers, PrintBackend, tray, embedded admin UI. | Windows (dev: any with Fake backend) |
| `crates/rusty-client` | Client binaries: `service` (loopback IPP, uploader, installer) and `tray` (UI, toasts). Also a `cli` mode for tests. | Windows |
| `admin-ui/` | Vanilla HTML/JS/CSS, no build step, embedded into the server. | - |
| `tools/` | Spike scripts (PowerShell), sample files. | - |
| `docs/` | PROGRESS, SPIKE-RESULTS, DECISIONS, guides. | - |

### 3.3 Print job flow

1. User prints from any app to the local printer `rusty-printer Kasir`.
2. Windows converts the document to whatever format the IPP Class Driver uses (**[VERIFY in S02]**: PDF / OXPS / PWG-raster) and sends an IPP `Print-Job` to `http://127.0.0.1:<port>/p/<local_id>`.
3. The client service saves the document to its local spool, answers `successful-ok`, and starts the upload.
4. Upload: `POST /api/v1/profiles/<profile_id>/jobs` (HTTPS, bearer token). The server stores the file, creates a job `queued`, replies with `job_id` and queue position.
5. The server worker of that profile takes the next job → `PrintBackend.print(...)` → `done` or `failed`.
6. Job events stream to the client over SSE; the tray shows toasts such as "Waiting in queue (#3)", "Printing", "Done", "Failed: <reason>". The server admin UI shows the same queue live.

### 3.4 Client onboarding flow

1. Tray: **Add server** → LAN discovery (UDP broadcast) or manual IP:port.
2. Client fetches `GET /api/v1/info`, shows server name + certificate fingerprint.
3. User enters the PIN → `POST /api/v1/pair` → token. The certificate fingerprint is **pinned** (trust-on-first-use, confirmed by the PIN).
4. Tray lists profiles (`GET /api/v1/profiles`). User ticks one or more, edits the local printer name.
5. The tray asks the service to install; the service (elevated) creates the Windows printer (§5.6). No UAC prompt for the user.

---

## 4. Technology decisions & conventions

| Need | Choice | Notes |
|---|---|---|
| Language | Rust (workspace) | See D1. Fallback: C#/.NET 8 if Win32 work blocks progress. |
| Async | `tokio` | |
| HTTP/API | `axum` + `hyper`; client `reqwest` (rustls) | |
| TLS | `rustls`, `rcgen` (self-signed server cert) | Client pins SHA-256 fingerprint. |
| DB | `rusqlite` (bundled), WAL | Numbered migrations. |
| Config | `serde` + `toml`/`json` | |
| Logging | `tracing` + file appender | Never log tokens, PINs or document contents. |
| Errors | `thiserror` (libs), `anyhow` (bins) | |
| Printing on server | **SumatraPDF.exe** as a child process (`-print-to`, `-print-settings`, `-silent`) | Separate process, GPLv3 license file bundled. Behind the `PrintBackend` trait so it can be replaced. |
| Printer list on server | PowerShell `Get-Printer \| ConvertTo-Json` | No Win32 enumeration code. |
| Printer install on client | PowerShell `Add-Printer`/`Remove-Printer` (or `printui.dll`, decided in S02) | |
| Tray | `tray-icon` (+ `tao`) ; toasts via `winrt-notification` or equivalent | |
| Discovery | UDP broadcast, manual IP fallback | mDNS is optional later. |
| Tests | `cargo test`, golden-bytes for IPP | |

**Conventions**
- `cargo fmt` and `cargo clippy -- -D warnings` must be clean before a step counts as done.
- No `unwrap()`/`expect()` on any path that handles external input.
- Windows-only code under `#[cfg(windows)]`; every Windows-facing trait has a cross-platform fake (`FakePrintBackend`, `FakeInstaller`).
- Server data: `%ProgramData%\RustyPrinter\server\` (`config.toml`, `data.db`, `spool\`, `logs\`, `tls\`). Client data: `%ProgramData%\RustyPrinter\client\` (`client.json`, `spool\`, `logs\`).
- Spool file names are `job-<id>.bin`, never derived from user input.
- Small commits, format `type(scope): message`.
- `docs/PROGRESS.md`: checklist S00…S12, each with notes, "Deviations", "Open issues".
- **Test printer:** use **Microsoft Print to PDF** on the server for all automated/manual print tests (no paper needed).

**Open decisions** (ask the human, record in `docs/DECISIONS.md`):
- D1 Language: Rust (default) vs C#/.NET 8.
- D2 License (Apache-2.0 suggested; note SumatraPDF is GPLv3 and only invoked as a separate program).
- D3 Ports: API default `47631` (TCP), discovery `47632` (UDP), client loopback IPP `47633` (TCP). All configurable. **Do not use 631.**
- D4 Whether the server also gets a Windows Service mode (default: tray app with autostart first).

---

## 5. Technical specification

### 5.1 Server API (`/api/v1`, HTTPS, JSON unless noted)

| Method | Path | Auth | Purpose |
|---|---|---|---|
| GET | `/info` | none | `{server_id, name, version, pairing_enabled}` only. No printer data. |
| POST | `/pair` | PIN in body | `{pin, client_name}` → `{client_id, token}`. Rate-limited. |
| GET | `/profiles` | bearer | Enabled profiles: `{id, name, printer_status, defaults}`. |
| POST | `/profiles/{id}/jobs` | bearer | Body = raw document. Headers: `X-Doc-Name`, `X-Doc-Format` (mime), `X-Options` (JSON: copies, sides, media, color, orientation). → `{job_id, position}`. |
| GET | `/jobs/{id}` | bearer | State, position, reason. Only the owning client. |
| DELETE | `/jobs/{id}` | bearer | Cancel (queued, or printing if the backend supports it). |
| GET | `/events` | bearer | SSE stream of the client's job events. |

The admin UI uses a separate namespace `/admin/api/...` that is reachable **only from 127.0.0.1** (no login needed in v1). Admin functions: list system printers, CRUD profiles, set/clear PIN, list/revoke clients, list queue per profile, cancel job, retry failed job, view recent history.

Limits: max body size (default 100 MB, configurable), header timeouts, per-IP connection limit.

### 5.2 Pairing & security

- Server generates a self-signed certificate at first run (`rcgen`, SAN = hostname + local IPs). Stored in `tls\`.
- Client pins the certificate SHA-256 fingerprint after a successful pairing and refuses to talk to the server if it changes (shows an explicit "server identity changed" warning).
- PIN stored hashed (Argon2 or salted SHA-256 minimum). Failed pairing attempts: after 5 failures from one IP, block that IP for 5 minutes; log each failure.
- Token: 32 random bytes, base64url. Server stores only a hash. The admin can revoke a client, which makes its token invalid immediately.
- The client stores its token in its data folder with ACL limited to SYSTEM and Administrators (service account).
- If no PIN is set, pairing is disabled (`pairing_enabled=false`).

### 5.3 Data model (server SQLite)

```sql
CREATE TABLE profiles (
  id TEXT PRIMARY KEY,            -- uuid
  name TEXT NOT NULL,             -- shown to clients
  windows_printer TEXT NOT NULL,  -- exact Windows printer name
  enabled INTEGER NOT NULL DEFAULT 1,
  defaults_json TEXT,             -- default copies/sides/media/color
  created_at TEXT NOT NULL
);
CREATE TABLE clients (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, token_hash TEXT NOT NULL,
  created_at TEXT NOT NULL, last_seen TEXT, revoked INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE jobs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profile_id TEXT NOT NULL, client_id TEXT NOT NULL,
  doc_name TEXT, format TEXT, bytes INTEGER, options_json TEXT,
  state TEXT NOT NULL,            -- queued|printing|done|failed|canceled
  reason TEXT, spool_path TEXT,
  created_at TEXT NOT NULL, started_at TEXT, finished_at TEXT
);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE audit (id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL, actor TEXT, action TEXT NOT NULL, detail TEXT);
```

On start, jobs left in `printing` go back to `queued` (or `failed` after N attempts). Queued jobs survive restarts.

### 5.4 Queue & printing (server)

- One worker task per enabled profile. FIFO by job id. One job at a time.
- `trait PrintBackend { fn list_printers() -> Vec<PrinterInfo>; fn print(printer, file, format, options) -> Result<()>; }`
- `SumatraBackend`: `SumatraPDF.exe -print-to "<printer>" -print-settings "<settings>" -silent <file>`; settings map: `copies` → `Nx`, `sides` → `duplex` / `duplexshort` / `simplex`, `media` → `paper=A4` etc., `color` → `color` / `monochrome`. Timeout per job (configurable); kill the process on timeout.
- `FakePrintBackend`: copies the file to an output folder (used on Linux/CI and for queue tests).
- If the document format is not PDF, behavior is decided by S02 (convert, or reject with a clear reason).
- Printer offline or error → job stays `queued` with `reason` and is retried with backoff; after N failures → `failed`. Never lose a job silently.
- Retention: delete spool files of finished jobs after N days (default 7); keep history rows 30 days.

### 5.5 Client loopback IPP (minimal)

> **S02 result (2026-12-16).** Two things the codec must do, both proven on Windows:
>
> - **Speak IPP 2.0.** Windows sends version `2.0` first and falls back to `1.1`. The wire
>   format of 2.0 (PWG 5100.11) is the same as 1.1 for the header, the groups, the attributes
>   and the values, so it is a version check and not a second parser.
> - **Answer in the version of the request.** An answer in 1.1 to a request in 2.0 is
>   refused by the client.
>
> The value syntax matters too: `printer-state-reasons` and `job-state-reasons` are **enums**
> (RFC 8011 §5.4, §5.3), not keywords. One wrong value syntax makes Windows refuse the whole
> answer and retry.

- Listens on `127.0.0.1:<port>` (HTTP, no TLS, no auth), path `/p/<local_id>` where `local_id` maps to one installed profile.
- Operations: `Get-Printer-Attributes`, `Validate-Job`, `Print-Job`, `Get-Job-Attributes`, `Get-Jobs` (return empty or the client's own recent jobs), `Cancel-Job`. Enable `Create-Job`/`Send-Document` **only if S02 shows Windows needs them**.
- The advertised attribute set (formats, duplex, media, color) comes from the profile info plus the result of S02. Keep it minimal.
- `Print-Job` flow: save the body to the client spool, respond `successful-ok` with a `job-id`, upload in the background. Uploads are retried with backoff if the server is unreachable; the tray shows the failure.
- Reject anything that is not from the loopback interface.

### 5.6 Printer installation (client)

> **S02 result, corrected (2026-12-16, run 3).** The winner is **method 2**: a Standard
> TCP/IP port with the *Microsoft IPP Class Driver*.
>
> ```powershell
> Add-PrinterPort -Name "rusty-spike-47633" -PrinterHostAddress "127.0.0.1" -PortNumber 47633
> Add-Printer -Name "rusty-printer spike" -DriverName "Microsoft IPP Class Driver" `
>     -PortName "rusty-spike-47633"
> ```
>
> The port reads as `RAW` in `Get-PrinterPort`, but the **driver** speaks HTTP over the
> socket, so Windows sends real IPP requests to it. The run 3 log shows Windows asking
> `Get-Printer-Attributes` (operation 0x000b) over exactly that port, with the user agent
> `Internet Print Provider`. **No optional Windows feature is needed**: the machine of run 3
> had no *Internet Printing Client* (`ippmon.dll` missing) and it still worked.
>
> The other methods fail for reasons that are now known:
> - `Add-Printer -ConnectionName` only accepts a UNC share name (`\\server\share`), never a
>   url, so it always fails with "Parameter set cannot be resolved".
> - `rundll32 printui.dll,PrintUIEntry` needs the *Internet Printing Client* feature; without
>   it, the port cannot be created at all.
> - `Add-Printer -IppURL` is the modern way, but it is not in the parameter set of the
>   PowerShell 5.1 that ships with Windows 10 build 19045.
>
> So the check that matters is not "is the port monitor `Internet Port`" but "does the port
> carry IPP", which means: the port is an Internet Port, **or** it is a TCP port on the
> right number with the *Microsoft IPP Class Driver* on it.

Done by the service (elevated), never by the tray. Strict validation: the printer name must be non-empty and free of control characters; the URI must be `http://127.0.0.1:<port>/p/<local_id>` for an id the service itself issued; no other command is accepted. Methods to try in S02 (**[VERIFY]**, record the winner):

1. `Add-Printer -ConnectionName "http://127.0.0.1:47633/p/<id>"` (may require the *Internet Printing Client* feature on Windows 10).
2. `Add-PrinterPort` + `Add-Printer -DriverName "Microsoft IPP Class Driver"`.
3. `rundll32 printui.dll,PrintUIEntry /if /b "<name>" /m "Microsoft IPP Class Driver" /r "<uri>"`.
4. Try `localhost` vs `127.0.0.1` vs the machine name if one of them is rejected.

Removal: `Remove-Printer` by the exact name the service created (kept in `client.json`).

### 5.7 Fallback plans if the loopback IPP approach fails (decide in S02)

> **Pending decision (2026-12-16).** Six Windows runs of S02 showed that Plan A needs the optional
> Windows feature *Internet Printing Client* (`ippmon.dll`), which was missing on the test machine
> while the feature reported itself as enabled. **Plan C is the leading candidate** and its duplex,
> file-overwrite and per-job-option problems have answers, but the human has not signed it off yet.
> See `docs/DECISIONS.md` D-007. **This section is unchanged until then.**

- **Plan B:** Standard TCP/IP **RAW** port to `127.0.0.1:<port>` with *Microsoft PS Class Driver* (documents arrive as PostScript; the server would need a PS→PDF converter — heavy, avoid if possible).
- **Plan C:** *Microsoft Print To PDF* driver on a local port whose "file name" is a fixed path in the client spool; the agent watches that file. Works but is racy (each job overwrites the file), so jobs must be serialized.

### 5.8 Discovery

Client sends a UDP broadcast datagram `RUSTY-DISCOVER` to `<port>`; each server replies with `{server_id, name, api_port}`. Always provide a manual `IP:port` entry. Discovery replies must contain no sensitive data.

### 5.9 Client ↔ tray control API

The service exposes `127.0.0.1:<control_port>` (JSON + SSE): list servers/profiles, add server (discover/pair), install/remove printer, list local jobs, and an event stream for toasts. The tray (user session) shows toasts because services cannot show UI. The control API accepts only the fixed operations above and validates every field.

---

## 6. STEP ROADMAP (build in order)

Block format: **Goal · Read · Write · Specification · Acceptance · Verify · Do not**.

### MILESTONE M0 — Foundation & proof (GATE)

#### S00 — Workspace scaffold
- **Goal:** a ready repo.
- **Read:** §3.2, §4.
- **Write:** root `Cargo.toml`, `rust-toolchain.toml`, `.github/workflows/ci.yml`, `crates/*/Cargo.toml` + empty sources, `docs/{PROGRESS,DECISIONS}.md`, `README.md`, `.gitignore`.
- **Specification:** crates `rusty-proto`, `rusty-ipp`, `rusty-server`, `rusty-client`. CI: `ubuntu-latest` (test proto/ipp/server with fake backend) and `windows-latest` (build all). PROGRESS.md contains the S00–S12 checklist.
- **Acceptance:** `cargo build --workspace` passes; CI green.
- **Verify:** `cargo fmt --check && cargo clippy --workspace -- -D warnings && cargo test --workspace`.
- **Do not:** write business logic.

#### S01 — `rusty-ipp`: minimal IPP codec
- **Read:** RFC 8010 summary below (§5.5 for operations).
- **Write:** `crates/rusty-ipp/**`, golden files under `crates/rusty-ipp/tests/golden/`.
- **Specification:** `parse(bytes) -> Result<(IppMessage, &[u8])>` and `encode(&IppMessage) -> Vec<u8>`. Message = `version(2) · operation/status(2) · request-id(4) · attribute groups · 0x03 · document data`. Support value tags: integer, boolean, enum, octetString, dateTime, resolution, rangeOfInteger, collections, text/name (with/without language), keyword, uri, uriScheme, charset, naturalLanguage, mimeMediaType. Response helpers `ok_response`/`error_response` that add `attributes-charset` and `attributes-natural-language`. Hard limits for attribute count, collection depth, value length.
- **Acceptance:** round-trip golden requests (Get-Printer-Attributes, Print-Job with data); truncated/random input returns `Err`, never panics.
- **Verify:** `cargo test -p rusty-ipp` + a short proptest/fuzz run.
- **Do not:** add networking or async dependencies.

#### S02 — Loopback spike (GATE — nothing else starts before this passes)
- **Goal:** prove that a locally installed Windows printer can deliver a document to our own listener, and find out in what format.
- **Read:** §3.3, §5.5, §5.6, §5.7, `crates/rusty-ipp`.
- **Write:** `crates/rusty-client/src/bin/spike.rs`, `tools/spike/*.ps1`, `docs/SPIKE-RESULTS.md`.
- **Specification:**
  - A tiny HTTP listener on `127.0.0.1:47633` implementing Get-Printer-Attributes, Validate-Job and Print-Job (save the body to `spool/`), logging every request fully (HTTP headers, operation, attributes, `document-format`, hex dump of the first bytes).
  - PowerShell scripts that try every install method in §5.6, with exact commands and clear output.
  - Try advertising different `document-format-supported` values (PDF only; PDF + PWG-raster; etc.) and observe what Windows sends.
  - **The human** runs everything on Windows 10 and Windows 11 and pastes the logs.
- **`docs/SPIKE-RESULTS.md` must answer:**
  1. Which install method works on Win10 and Win11 (exact commands), and whether admin rights or an optional Windows feature is needed.
  2. Which IPP operations Windows sends (Print-Job vs Create-Job + Send-Document).
  3. Which document format arrives (PDF / OXPS / PWG-raster / other) and which advertised attributes control it.
  4. The minimum attribute set that makes Windows accept the printer and show duplex/paper/color options.
  5. Whether `localhost`, `127.0.0.1` and a non-standard port all work.
  6. The result of printing a multi-page Word document, a browser page and an image.
- **Acceptance:** a document printed from Word and from a browser on Win10 and Win11 arrives intact in `spool/`. If the format is not PDF: decide (a) change advertised attributes so Windows sends PDF, or (b) add a conversion step (record as **S02b**), or (c) switch to Plan B/C in §5.7.
- **Verify:** the human marks **PASSED** in `PROGRESS.md`.
- **Do not:** continue to S03 before S02 passes. Do not guess test results.

---

### MILESTONE M1 — The server can print

#### S03 — PrintBackend, printer list, SumatraPDF printing
- **Read:** §4, §5.4.
- **Write:** `crates/rusty-server/src/backend/{mod.rs,sumatra.rs,fake.rs,powershell.rs}`, `crates/rusty-server/src/bin/rusty-cli.rs` (or a `cli` subcommand), `docs/SPIKE-RESULTS.md` (append), `third_party/README.md` (how to obtain SumatraPDF; do not commit the binary unless the human decides).
- **Specification:** `PrintBackend` trait, `SumatraBackend`, `FakePrintBackend`, printer listing via PowerShell JSON. CLI: `printers --json` and `print --printer "<name>" file.pdf --copies N --sides duplex|duplexshort|simplex --color color|monochrome --media A4`. Unit tests for the options → Sumatra settings mapping (runnable on Linux).
- **Acceptance:** `rusty-cli print --printer "Microsoft Print to PDF" file.pdf` produces a PDF; on a real printer, duplex and copies work (manual test).
- **Verify:** unit tests + manual test; record results in PROGRESS.
- **Do not:** add networking, database or UI.

---

### MILESTONE M2 — Pair and print end-to-end (no GUI)

#### S04 — Server core: config, DB, TLS, pairing
- **Read:** §5.1 (info, pair), §5.2, §5.3.
- **Write:** `crates/rusty-proto/**`, `crates/rusty-server/src/{config.rs,db.rs,tls.rs,api.rs,auth.rs,main.rs}`, migrations.
- **Specification:** load config; create DB; generate the certificate; HTTPS server with `/info` and `/pair`; PIN hashing; rate limit + lockout; token issue + bearer middleware; CLI subcommands to manage the server without a UI for now (`profile add|list|remove`, `pin set|clear`, `client list|revoke`).
- **Acceptance:** with `curl`/a test client: wrong PIN → 401 and lockout after 5 tries; correct PIN → token; token works on `/profiles`; revoked token → 401.
- **Verify:** integration tests with the fake backend (cross-platform).
- **Do not:** implement jobs or UI.

#### S05 — Server job intake, queue, workers
- **Read:** §5.1 (jobs), §5.3, §5.4.
- **Write:** `crates/rusty-server/src/{queue.rs,worker.rs,api.rs}` (extend).
- **Specification:** `POST /profiles/{id}/jobs`, `GET /jobs/{id}`, `DELETE /jobs/{id}`; per-profile worker; restart recovery; offline-printer handling with backoff; spool retention job.
- **Acceptance:** two clients submit to two profiles concurrently, jobs print in order per profile and in parallel across profiles; killing the server mid-queue loses nothing; cancel works for a queued job.
- **Verify:** integration tests with the fake backend + manual test with *Microsoft Print to PDF*.
- **Do not:** add SSE or UI yet.

#### S06 — Client core (CLI): discover, pair, upload
- **Read:** §3.4, §5.2, §5.8.
- **Write:** `crates/rusty-client/src/{discovery.rs,pairing.rs,api_client.rs,config.rs}`, a `cli` mode (`discover`, `pair`, `profiles`, `send <file>`).
- **Specification:** UDP discovery + manual IP, certificate fingerprint pinning, token storage, multi-server config, `send` uploads a file to a profile and prints the returned position.
- **Acceptance:** `rusty-client cli pair` + `send file.pdf` results in a printed document on the server.
- **Verify:** integration tests against the real server code with the fake backend; manual test across two PCs.
- **Do not:** touch Windows printers or IPP.

#### S07 — Client service: loopback IPP + printer install
- **Read:** §5.5, §5.6, `docs/SPIKE-RESULTS.md`.
- **Write:** `crates/rusty-client/src/{ipp_listener.rs,installer.rs,uploader.rs,service.rs}`.
- **Specification:** implement exactly what S02 proved: listener, installer using the winning method, uploader with retry and local spool, Windows Service mode (`service install|uninstall|run`) plus a console mode. CLI: `install-profile <server> <profile> --name "..."`, `remove-profile`.
- **Acceptance:** after `install-profile`, the printer appears in Devices and Printers; printing from Word and a browser on Win10 and Win11 produces paper (or a PDF) on the server.
- **Verify:** unit tests for validation + manual E2E on Win10 and Win11.
- **Do not:** build a UI; do not accept any helper command outside §5.6.

---

### MILESTONE M3 — Queue visibility

#### S08 — Events, queue position, notifications, cancel
- **Read:** §3.3 (step 6), §5.1 (`/events`), §5.9.
- **Write:** server `events.rs` + API; client `events.rs`, `control_api.rs`.
- **Specification:** SSE stream per client (queued with position, printing, done, failed with reason, canceled); the client service re-publishes events on its control API; position updates when jobs ahead finish; client-side cancel.
- **Acceptance:** a CLI listener on the client prints "waiting #3 → #2 → #1 → printing → done" for a job behind two others; losing and regaining the server connection resumes events.
- **Verify:** integration tests with the fake backend.
- **Do not:** build tray UI yet.

---

### MILESTONE M4 — User interfaces

#### S09 — Server tray + admin web UI
- **Read:** §5.1 (admin namespace), §5.3.
- **Write:** `crates/rusty-server/src/{tray.rs,admin_api.rs}`, `admin-ui/{index.html,app.js,style.css}`, embedding code.
- **Specification:** tray icon (open admin, status, quit), autostart toggle; admin UI: detected printers → "create profile", profile list (rename, enable/disable, defaults), PIN set/clear, paired clients (revoke), **live queue per profile** (cancel, retry), recent history. Localhost-only.
- **Acceptance:** a non-technical admin can create two profiles from two printers, set a PIN, and see/cancel jobs without touching a terminal.
- **Verify:** API handler tests + manual UI test.
- **Do not:** use a build-step frontend framework.

#### S10 — Client tray UI
- **Read:** §3.4, §5.9.
- **Write:** `crates/rusty-client/src/tray/**`.
- **Specification:** tray icon; windows/menus for: add server (scan list + manual IP), PIN entry, profile picker with editable local printer name, list/remove installed printers; toast notifications from the event stream ("Waiting in queue #3", "Printing", "Done", errors); autostart at logon.
- **Acceptance:** a non-admin user can pair, install `rusty-printer <profile>`, print from Word and see the queue toast, without UAC prompts.
- **Verify:** manual test on Win10 and Win11.
- **Do not:** duplicate logic that belongs in the service.

---

### MILESTONE M5 — Packaging & hardening

#### S11 — Installers & autostart
- **Write:** `installer/**`, `docs/INSTALL.md`.
- **Specification:** server installer (binary, SumatraPDF, data folder, firewall rule for API/UDP ports, tray autostart); client installer (service + tray autostart, firewall not needed for loopback). Silent install flags. Clean upgrade keeps config/DB/token; clean uninstall (option to remove installed printers).
- **Acceptance:** silent install/upgrade/uninstall succeeds on clean Win10 and Win11 VMs.
- **Do not:** code-sign (backlog).

#### S12 — End-to-end test matrix & docs
- **Write:** `docs/TEST-REPORT.md`, `docs/ADMIN-GUIDE.md`, `docs/TROUBLESHOOTING.md`, final `README.md`.
- **Specification:** run the matrix below, record results and known limitations; write guides so someone new can install and use the system.
- **Acceptance:** every row is passed or documented as a limitation.

| # | Scenario | Win10 | Win11 |
|---|---|---|---|
| 1 | 1-page PDF from a browser | ☐ | ☐ |
| 2 | Multi-page Word document | ☐ | ☐ |
| 3 | Duplex long/short edge | ☐ | ☐ |
| 4 | Copies > 1 | ☐ | ☐ |
| 5 | A4 / Letter / Legal | ☐ | ☐ |
| 6 | Monochrome vs color | ☐ | ☐ |
| 7 | Large job (50+ MB) | ☐ | ☐ |
| 8 | Cancel while queued | ☐ | ☐ |
| 9 | Wrong PIN / lockout / revoked client | ☐ | ☐ |
| 10 | Printer offline, then online | ☐ | ☐ |
| 11 | Server restart with queued jobs | ☐ | ☐ |
| 12 | Server unreachable while printing (client retry) | ☐ | ☐ |
| 13 | Two profiles on one server, 2+ clients | ☐ | ☐ |
| 14 | Upgrade keeps config/DB/token | ☐ | ☐ |

---

## 7. Post-v1 backlog (do not start without instruction)

1. Linux client (a CUPS backend or `lpadmin` script that forwards to the same server API).
2. Server as a Windows Service (D4).
3. Quotas, per-user reports, follow-me printing.
4. macOS, Android, iOS clients.
5. Cross-subnet discovery (mDNS reflector / unicast).
6. Per-profile PIN or per-client profile permissions.
7. Code signing, auto-update.
8. Replace SumatraPDF with an in-process renderer (PDFium + GDI) if needed.
9. Encrypted-at-rest spool, admin UI login for remote admin.

*End of BLUEPRINT.md.*
