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

**Why this design:** the client never needs the vendor driver, and we control both ends of the network protocol, so there is no IPP-over-network compatibility problem, no AD integration and no certificate distribution. The only "standard" interface on the client is a Windows printer that Windows itself already knows how to drive.

> **Intake path (decided 2026-12-16, `docs/DECISIONS.md` D-007).** The client receives a job
> through a **local file drop**, not through a loopback IPP endpoint. Windows renders the document
> with the *Microsoft Print To PDF* driver into a file in the client spool; the client service
> watches that folder and uploads the file. The reason is measured, not guessed: the *Microsoft IPP
> Class Driver* can only send a job through the IPP port monitor (`ippmon.dll`), which is an
> **optional Windows feature** that was missing on the test machine while the feature reported
> itself as enabled — so the printer was installed, the print dialog reported success, and the
> spooler dropped the job without a word. The file drop needs no optional feature, so it survives
> a Windows update. The price is that the print options have to travel next to the document
> instead of inside it (§5.5); the server reassembles them (§5.4).

**Non-goals (v1):** quotas/billing, follow-me printing, AD/LDAP, cross-subnet discovery, macOS/iOS/Android, Linux client (backlog §7), scanning, code signing.

---

## 2. Concepts & rules

- **Profile = exactly one physical printer.** One server can have many profiles (one per printer). There is no pool/failover logic.
- **Per-profile queue.** Each profile has its own FIFO queue and its own worker; one job at a time per profile. Jobs on printer A never block printer B.
- **Pairing:** the admin sets a PIN on the server (6 digits recommended). The PIN is asked **only when a client pairs**. A successful pairing returns a long random **token** that the client stores. Afterwards no PIN is needed.
- **One client can pair with several servers**; the client config is a list of servers from day one.
- **Local printer on the client:** one Windows printer per installed profile, named by the user (default `rusty-printer <profile name>`). The user picks the destination by picking the printer. Every profile gets its **own folder and its own file port** (`<spool>\<profile_id>\out.pdf`), so two profiles never share a file.
- **Queue lives in rusty-printer**, not in the Windows spooler. The server hands the real spooler one job at a time, so the Windows spooler is almost always empty.

---

## 3. Architecture

### 3.1 Topology

```
 USER PC (Windows 10/11)                                   SERVER PC
 ┌──────────────────────────────────────┐                  ┌─────────────────────────────────────┐
 │ any app ─► "rusty-printer Kasir"     │                  │ rusty-server (tray + web admin UI)  │
 │        (Microsoft Print To PDF drv)  │                  │  ├─ HTTPS API  (pair, profiles, jobs)│
 │                 │ file drop          │   HTTPS + token  │  ├─ SQLite: profiles/clients/jobs   │
 │                 ▼                    │ ───────────────► │  ├─ queue + 1 worker per profile    │
 │ rusty-client service (LocalSystem)   │ ◄── SSE events ─ │  └─ PrintBackend ─► SumatraPDF      │
 │  ├─ spool watcher (file pickup)      │                  │                     │               │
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
| `crates/rusty-ipp` | **Parked.** The IPP codec (RFC 8010) is done and green, but the client intake no longer speaks IPP. It stays in the workspace as a reference until the v1 scope is confirmed. | any |
| `crates/rusty-server` | Server Windows Service: config, SQLite, HTTPS API, queue/workers and PrintBackend; separate logged-in process: tray and embedded admin UI. | Windows (dev: any with Fake backend) |
| `crates/rusty-client` | Client binaries: `service` (spool watcher, uploader, installer) and `tray` (UI, toasts). Also a `cli` mode for tests. | Windows |
| `admin-ui/` | Vanilla HTML/JS/CSS, no build step, embedded into the server. | - |
| `tools/` | Spike scripts (PowerShell), sample files. | - |
| `docs/` | PROGRESS, SPIKE-RESULTS, DECISIONS, guides. | - |

### 3.3 Print job flow

1. User prints from any app to the local printer `rusty-printer Kasir`.
2. Windows renders the document with the *Microsoft Print To PDF* driver into a PDF file at the
   fixed path of the local port (`<spool>\<profile_id>\out.pdf`). The document is now a **picture
   of the page**, so the print options are no longer inside it — they travel beside it (§5.5).
3. The client service picks the file up safely (§5.5), moves it to
   `spool\<profile_id>\job-<id>.pdf` and starts the upload.
4. Upload: `POST /api/v1/profiles/<profile_id>/jobs` (HTTPS, bearer token) with the options in the
   `X-Options` header (§5.1). The server stores the file, creates a job `queued`, replies with
   `job_id`, the queue position and the settings it will actually use (`X-Applied-Options`).
5. The server worker of that profile takes the next job → `PrintBackend.print(...)` → `done` or
   `failed`. The backend turns the options into the print command and **overrides what the real
   printer cannot do** (§5.4).
6. Job events stream to the client over SSE; the tray shows toasts such as "Waiting in queue (#3)",
   "Printing", "Done", "Failed: <reason>". The server admin UI shows the same queue live.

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
| Printer list on server | PowerShell `Get-Printer | ConvertTo-Json`, plus `Get-PrintConfiguration` for the papers and the duplex | No Win32 enumeration code. The papers and the duplex come from the DEVMODE of each printer, because the supervisor of 5.4 needs them. |
| Printer install on client | PowerShell `Add-PrinterPort` (a file path) + `Add-Printer` with the *Microsoft Print To PDF* driver, and `Remove-Printer` | decided in S02, see §5.6 |
| Job intake on client | A file in the client spool that the service watches | decided in S02, see §5.5 |
| Print options | Travel next to the document in the `X-Options` header; the server reassembles them | see §5.1 and §5.4 |
| Tray | `tray-icon` (+ `tao`) ; toasts via `winrt-notification` or equivalent | |
| Discovery | UDP broadcast, manual IP fallback | mDNS is optional later. |
| Tests | `cargo test`, golden-bytes for IPP (parked crate) | |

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
- D3 Ports: API default `47631` (TCP), discovery `47632` (UDP), client control API `47633` (TCP).
  All configurable. **Do not use 631.** (Decided 2026-12-16: the client loopback IPP port is gone with
  the IPP intake path; `47633` is now the client control API.)
- D4 (decided 2026-12-30): the Server API, queue, and print workers run as an automatic Windows Service; its dashboard and tray run in the logged-in user's session.

---

## 5. Technical specification

### 5.1 Server API (`/api/v1`, HTTPS, JSON unless noted)

| Method | Path | Auth | Purpose |
|---|---|---|---|
| GET | `/info` | none | `{server_id, name, version, pairing_enabled}` only. No printer data. |
| POST | `/pair` | PIN in body | `{pin, client_name}` → `{client_id, token}`. Rate-limited. |
| GET | `/profiles` | bearer | Enabled profiles: `{id, name, printer_status, defaults}`. |
| POST | `/profiles/{id}/jobs` | bearer | Body = raw document. Headers: `X-Doc-Name`, `X-Doc-Format` (mime), `X-Options` (JSON: copies, sides, media, color, orientation). → `{job_id, position}` and the response header `X-Applied-Options` (the settings the server will really use). |
| GET | `/jobs/{id}` | bearer | State, position, reason. Only the owning client. |
| DELETE | `/jobs/{id}` | bearer | Cancel (queued, or printing if the backend supports it). |
| GET | `/events` | bearer | SSE stream of the client's job events. |

The admin UI uses a separate namespace `/admin/api/...` that is reachable **only from 127.0.0.1** (no login needed in v1). Admin functions: list system printers, CRUD profiles, set/clear PIN, list/revoke clients, list queue per profile, cancel job, retry failed job, view recent history.

Limits: max body size (default 100 MB, configurable), header timeouts, per-IP connection limit.

**The `X-Options` header.** The client sends the print options next to the document, because the
document is a PDF written by the *Microsoft Print To PDF* driver and the print options are not
inside it any more (§5.5). The JSON holds:

| Field | Values | Meaning |
|---|---|---|
| `sides` | `simplex` \| `duplex` \| `duplexshort` | printed on both sides or not |
| `copies` | positive integer, capped | how many copies the server prints |
| `color` | `color` \| `monochrome` | the server prints in colour or in black |
| `media` | `A4` \| `Letter` \| `Legal` | the paper the client asked for |
| `orientation` | `portrait` \| `landscape` | the orientation the client used |

The header is **untrusted input** (§0.11): only the values above are accepted, the counts must be
positive and are capped, and the header has a size limit. An unknown field is an error, not
something to ignore.

**The server is the supervisor.** The client may ask; the server decides and says what it did. The
real printer wins: if the server printer has A4 and the client asks for Letter, the server prints
A4. If the server printer cannot do duplex, the server prints simplex and reports it. Copies are
always honoured, because there is no physical limit on them. The settings the server really used
come back in the response header **`X-Applied-Options`**, so the client can show the truth to the
user instead of letting the Windows print dialog lie.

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
- `SumatraBackend`: `SumatraPDF.exe -print-to "<printer>" -print-settings "<settings>" -silent <file>`.
  The settings are the tokens of the **documentation of SumatraPDF itself**, and the case matters:
  - `copies` -> `3x` (the number of copies is a token of its own, **not** `copies=3`)
  - `sides` -> `simplex` / `duplexlong` (long edge) / `duplexshort` (short edge)
  - `media` -> `paper=A4`, `paper=letter`, `paper=legal`, `paper=A3`, `paper=A5`, `paper=A6`,
    `paper=A2`, `paper=tabloid`, `paper=statement`, `paper=auto`
  - `color` -> `color` / `monochrome`
  - `orientation` -> `portrait` / `landscape`
  - `fit` is **always** sent, so the document is scaled onto the paper and never cropped.
  - the paper goes **twice**: the name (`paper=A4`) and the number (`paperkind=9`, the number of
    the paper in the `DMPAPER_*` list of Windows). SumatraPDF matches the name against the
    names that the driver of the printer uses and takes it only when it is exactly the name
    of the driver; a driver that calls the A4 "A4 210 x 297 mm" makes `paper=A4` be ignored.
    The number is the same on every machine. The list is read from left to right and the last
    one wins, so the number goes **after** the name.
  Timeout per job (configurable); kill the process on timeout.
- The token `ignore-pdf-print-settings` is **not** sent. It is a token of SumatraPDF 3.7, and
  the program that is used is 3.6.1, which does not know it.
- `FakePrintBackend`: copies the file to an output folder (used on Linux/CI and for queue tests).
- The document format is **always PDF**: the client sends what the *Microsoft Print To PDF* driver wrote. A body that is not a PDF is rejected with a clear reason, never converted on the server.
- **The backend is the supervisor** (see §5.1). It knows what the real printer can do, so it overrides the request:
  - the paper of the printer wins over the paper the client asked for (`paper=`), so the document is scaled onto the paper and never cropped;
  - the duplex support of the printer wins over the request;
  - the colour mode of the profile wins over the request when the profile says so;
  - the copies are always honoured.
  Every override is recorded, and the settings that were really used go back to the client in `X-Applied-Options`. The job row keeps them, so the admin UI can show what happened.
- The orientation is taken from the request, but the backend corrects it against the page size of the PDF, so a landscape document is never printed on a portrait sheet.
- Printer offline or error → job stays `queued` with `reason` and is retried with backoff; after N failures → `failed`. Never lose a job silently.
- Retention: delete spool files of finished jobs after N days (default 7); keep history rows 30 days.

### 5.5 Client intake: the local file drop

> **Decided 2026-12-16 (`docs/DECISIONS.md` D-007, ACTIVE).** The client receives a job through a
> **file drop**, not through a loopback IPP endpoint. The IPP path needed the optional Windows
> feature *Internet Printing Client* (`ippmon.dll`); on the test machine that file was missing
> while the feature reported itself as enabled, so the printer was installed, the print dialog
> reported success, and the spooler dropped the job without a word. Six Windows runs produced that
> proof (`docs/SPIKE-RESULTS.md`). The file drop needs no optional feature.

- The client service watches the client spool folder. Every installed profile has **one local
  printer** with **one file port**: a local port whose name is the path
  `<spool>\<profile_id>\out.pdf`. Windows renders the job there with the *Microsoft Print To PDF*
  driver.
- **One printer per profile, so the client can choose the destination.** A server with two printers
  has two profiles, and a client that installs both gets **two local printers** with two different
  names (default `rusty-printer <profile name>`, editable by the user). The user prints to
  whichever printer they want; each one writes into its own folder, so the watcher always knows
  which profile the document belongs to. The profile decides the physical printer, the paper, the
  colour and the duplex on the server.
- **Picking the file up safely.** The port is one fixed path, so a second job overwrites the first
  one. The service must never lose a document (§5.4). The rules:
  1. The service moves the file to `spool\<profile_id>\job-<id>.pdf` as soon as it is complete,
     and only then is the port free for the next job.
  2. "The file is complete" is decided by opening it **exclusively** (`FileShare.None`): the
     spooler holds a handle while it writes, so the open fails with an IOException until the write
     is done. A second lock: the size did not change for N milliseconds.
  3. If the driver writes a temporary file and renames it, the pickup is a **rename** instead of a
     copy. NTFS allows renaming a file that is open, and the renamed path cannot be overwritten by
     the next job.
     - **PROVEN in S02b** (`docs/SPIKE-C-RESULTS.md` runs 4 and 5): the *Microsoft Print To PDF*
       driver writes the file **in place**, at the path of the port. The rename is what the service
       does, and it works. The exclusive open was also seen on the machine: the port file was
       reported as LOCKED while the spooler was still writing it.
     - **The job number must never be reused.** A rename on Windows overwrites the file that is
       already there, so a restart of the client that starts the numbering at 1 again destroys the
       documents of the earlier runs. The service reads the highest number in the folder and
       continues there.
  4. The fallback when neither is enough: N file ports (`out0.pdf`…`outN-1.pdf`) rotated. That puts
     N entries in Devices and Printers, so it is the fallback, not the default.
     - **Measured in S02b:** the service needs about a second to take a document, and two prints
       that follow each other within that second make the second one overwrite the first. So a
       print that arrives too soon is a **lost document**. The service has to drain the port as
       fast as it can, and the client has to warn the user when the port is still busy.
  5. Two jobs **for different profiles** never collide, because each profile has its own folder.
     Only two jobs for the *same* profile collide, and the rules above serialise them.
- **The print options travel next to the document**, in the `X-Options` header (§5.1). They cannot
  travel inside it: a PDF written by the driver is a picture of the page, so the paper, the
  orientation and the colour are baked into it and the duplex is gone. The client service sends
  the options it holds (the tray settings plus the DEVMODE of the printer) and the server
  reassembles them (§5.4).
- The client service **locks the DEVMODE** of the printer it installed (paper, orientation, colour,
  and **copies = 1**), so the PDF matches the server printer by default and `X-Options` only carries
  the correction. Copies are made by the server, never by the driver.
  - **The DEVMODE lock decides the paper of the PDF.** Measured on a real Windows 10
    (`docs/SPIKE-C-RESULTS.md` run 6): the printer was set to A4 with `Set-PrintConfiguration`,
    and **Word printed A4** (MediaBox 595 x 842 points). The same printer, the same Word and the
    same way of printing had printed Letter in run 5, and the only difference was that in run 6
    the settings of the printer were really written.
  - **So the write has to land, and it has to be checked.** A write that leaves the printer with
    an empty DEVMODE is worse than no write, because the printer then falls back to the default
    of the driver and prints on the wrong paper without a word. The client service therefore
    reads the settings back after it writes them, and refuses a write that did not land.
  - The way to write them is `Set-PrintConfiguration` / `Get-PrintConfiguration`. The native
    `DocumentProperties` call of `winspool.drv` was tried and **removed**: the write was accepted
    but the buffer that came back held the path of the registry of the driver instead of a
    DEVMODE, so every field was garbage and the settings never reached the driver.
  - What the client can still promise: the number of copies is 1 (so the fixed file port is never
    overwritten by a second copy), and the duplex is never set on the client, because the duplex
    of a PDF is gone anyway (§5.4).
- Uploads are retried with backoff if the server is unreachable; the tray shows the failure.
- The service checks on start that its printer is still there. If the user deleted it, or if the
  *Microsoft Print To PDF* driver was uninstalled, the service reinstalls what is missing.

### 5.6 Printer installation (client)

> **Decided 2026-12-16 (`docs/DECISIONS.md` D-007, ACTIVE).** The printer is a local printer
> with the *Microsoft Print To PDF* driver on a **file port** — a local port whose name is the path
> of the file the driver has to write.
>
> ```powershell
> $port = "C:\ProgramData\RustyPrinter\client\spool\<local_id>.pdf"
> Add-PrinterPort -Name $port
> Add-Printer -Name "rusty-printer Kasir" -DriverName "Microsoft Print To PDF" -PortName $port
> ```
>
> The port name is a **file path**, not a UNC share and not a url. That is what makes the driver
> write the PDF straight to that path instead of opening the "Save Print Output As" dialog, so the
> job never needs the user.
>
> The printer shows up in *Printers & scanners* (Windows 11) and *Devices and Printers* (Windows 10)
> and in the printer dropdown of every app, exactly like any other printer. The driver label reads
> "Microsoft Print To PDF", so the tray has to say plainly what the printer is.
>
> **What the IPP methods of S02 taught us, so they are not tried again:**
> - `Add-Printer -ConnectionName` only accepts a UNC share name (`\\server\share`), never a
>   url, so it always fails with "Parameter set cannot be resolved".
> - `rundll32 printui.dll,PrintUIEntry` needs the *Internet Printing Client* feature; without it
>   the port cannot be created, and it pops the modal error `0x00000704`.
> - `Add-Printer -IppURL` is the modern way, but it is not in the parameter set of the
>   PowerShell 5.1 that ships with Windows 10 build 19045.
> - `Add-PrinterPort` (TCP) with the *Microsoft IPP Class Driver* installs a printer and the
>   renderer talks to it, but **no job ever arrives**, because that driver sends through the IPP
>   port monitor (`ippmon.dll`), an optional feature. Six runs proved it (`docs/SPIKE-RESULTS.md`).

**One local printer per profile.** A server with several printers has one profile per printer, and
the client installs one Windows printer per profile. The name defaults to `rusty-printer <profile
name>` and the user may change it in the tray; the name must stay unique on the client, because
Windows refuses two printers with the same name. The **port path is per profile**
(`<spool>\<profile_id>\out.pdf`), so two profiles never share a file and the watcher always knows
which profile a document belongs to.

**The DEVMODE of each installed printer is locked** by the service, to the capabilities of that
profile: paper, orientation, colour and **copies = 1**. Two printers that both point at the same
server profile must not fight over one file.

Done by the service (elevated), never by the tray. Strict validation: the printer name must be non-empty and free of control characters; the port path must be inside the client spool folder, must match `<spool>\<profile_id>\out.pdf` for a profile the client installed, and must end in `.pdf`; the name of the driver must be exactly `Microsoft Print To PDF`; no other command is accepted.

Removal: `Remove-Printer` by the exact name the service created and `Remove-PrinterPort` by the
exact path (both kept in `client.json`).

### 5.7 Intake paths that were considered

> **Decided 2026-12-16 (`docs/DECISIONS.md` D-007, ACTIVE).** Plan C is the intake path. Plan A
> and Plan B are **not used**. The reasons are measured, and the whole story is in
> `docs/SPIKE-RESULTS.md`.

- **Plan A (IPP loopback)** — a listener on `127.0.0.1` that answers `Get-Printer-Attributes` and
  `Print-Job`. The codec is done (`crates/rusty-ipp`, green) and the answer was accepted by
  Windows, but the *Microsoft IPP Class Driver* sends through the **IPP port monitor**
  (`ippmon.dll`), an **optional Windows feature**. On the test machine that file was missing while
  the feature reported itself as enabled: the printer installed, the print dialog reported success,
  and the spooler dropped the job without a word. Six runs. The path is also the one that a
  Windows update can break, because the feature can be removed from the image.
- **Plan B (PostScript)** — a Standard TCP/IP **RAW** port with the *Microsoft PS Class Driver*.
  The documents arrive as PostScript, so the server would need a PS→PDF converter on top, and that
  driver is rare on modern Windows 11. Heavy; avoided.
- **Plan C (file drop)** — the *Microsoft Print To PDF* driver on a local port whose "file name" is
  a fixed path in the client spool; the service watches that file. **Chosen.** It needs no optional
  Windows feature, the document is always a PDF, and the print options travel next to the
  document (§5.1). The two problems it brings — the file overwrite race and the print options that
  are baked into the PDF — are handled in §5.5 and §5.4.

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

#### S01 — `rusty-ipp`: minimal IPP codec — **DONE, PARKED**
- **Read:** RFC 8010 summary below (§5.5 for operations).
- **Status:** finished and green (33 tests, golden bytes). The codec is **parked**: the intake path
  is Plan C (§5.5) and no longer speaks IPP. The crate stays in the workspace as a reference; it is
  not deleted until the v1 scope is confirmed.
- **Write:** `crates/rusty-ipp/**`, golden files under `crates/rusty-ipp/tests/golden/`.
- **Specification:** `parse(bytes) -> Result<(IppMessage, &[u8])>` and `encode(&IppMessage) -> Vec<u8>`. Message = `version(2) · operation/status(2) · request-id(4) · attribute groups · 0x03 · document data`. Support value tags: integer, boolean, enum, octetString, dateTime, resolution, rangeOfInteger, collections, text/name (with/without language), keyword, uri, uriScheme, charset, naturalLanguage, mimeMediaType. Response helpers `ok_response`/`error_response` that add `attributes-charset` and `attributes-natural-language`. Hard limits for attribute count, collection depth, value length.
- **Acceptance:** round-trip golden requests (Get-Printer-Attributes, Print-Job with data); truncated/random input returns `Err`, never panics.
- **Verify:** `cargo test -p rusty-ipp` + a short proptest/fuzz run.
- **Do not:** add networking or async dependencies.

#### S02 — Loopback spike (GATE — **CLOSED, the Plan A path did not survive**)
- **Result:** the spike proved the *protocol* works (Windows accepted the answers, the codec is
  green) but **not the transport**: the *Microsoft IPP Class Driver* needs the IPP port monitor
  (`ippmon.dll`), an optional Windows feature that was missing on the test machine. The printer
  installed, the print dialog reported success, and the spooler dropped every job. Six Windows runs
  (`docs/SPIKE-RESULTS.md`). The gate is replaced by **S02b** (the Plan C spike) and S03–S12 stay
  blocked until it passes.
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
- **Specification:** `PrintBackend` trait, `SumatraBackend`, `FakePrintBackend`, printer listing via PowerShell JSON. CLI: `printers --json` and `print --printer "<name>" file.pdf --copies N --sides duplex|duplexshort|simplex --color color|monochrome --media A4`. Unit tests for the options -> Sumatra settings mapping (runnable on Linux).
- **What was built (2026-12-17):** `crates/rusty-proto/src/options.rs` (the options that travel next to the document), `crates/rusty-server/src/backend/{mod,sumatra,fake,powershell}.rs`, `crates/rusty-server/src/bin/rusty-cli.rs`, `tools/s03/**`, `third_party/README.md`.
- **The tokens of SumatraPDF were checked against the source of SumatraPDF 3.6.1, not only against its documentation.** The number of copies is `3x` and not `copies=3`, the duplex is `duplexlong` for the long edge and `duplexshort` for the short one, and `fit` is always sent, so a document is scaled onto the paper and never cropped. The paper goes as the name **and** as the number (`paperkind=`), because the name only works when it is exactly the name of the driver.
- **The Windows run happened and it printed.** SumatraPDF left with the code 0 and the PDF came out with 603063 bytes and the header `%PDF-1.7`. Two copies of one page made two pages.
- **The run passed (2026-12-17).** The list of the printers gives all ten printers of the machine with their papers, taken from the names that the driver uses, and `pdfinfo` says that the PDF has two pages and is A4. Two copies of one page made two pages.
- **Still missing:** a run on a real printer for the duplex. Every printer of the machine answers 0 for the duplex, and the `Fax` answers -1, so the driver of those printers reports one way of printing. Whether the printer can print on both sides on its own is a fact about the printer, and not about the driver, and the software cannot answer it. The package is `/home/ubuntu/azalea-projects/s03-print.zip`.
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
- **Status (2026-12-17): the acceptance is met and proven on Linux.** The server stood up and
  answered over HTTPS with `curl`: `GET /info` 200, a wrong PIN 401, the right PIN 201 and a
  token, `/profiles` with the token 200 and without the token 401, a token that was taken away
  401, and six wrong PINs from one address gave `401 401 401 401 429 429` with the right PIN
  still 429 while the address was locked out. The command line of the server has the
  subcommands of the specification. The cross build for `x86_64-pc-windows-gnu` is green.
  **Still open: the run on a real Windows**, where only the folder of the data
  (`%ProgramData%\rusty-printer`) and the certificate of the server on a real machine are
  different from what was proven.

#### S05 — Server job intake, queue, workers
- **Read:** §5.1 (jobs), §5.3, §5.4.
- **Write:** `crates/rusty-server/src/{queue.rs,worker.rs,api.rs}` (extend).
- **Specification:** `POST /profiles/{id}/jobs`, `GET /jobs/{id}`, `DELETE /jobs/{id}`; per-profile worker; restart recovery; offline-printer handling with backoff; spool retention job.
- **Acceptance:** two clients submit to two profiles concurrently, jobs print in order per profile and in parallel across profiles; killing the server mid-queue loses nothing; cancel works for a queued job.
- **Verify:** integration tests with the fake backend + manual test with *Microsoft Print to PDF*.
- **Do not:** add SSE or UI yet.
- **Status (2026-12-17): the code is done and it is proven on Linux.** The server stood up and
  answered `curl` over HTTPS: a job was accepted with `{"job_id":1,"position":1}` and the header
  `X-Applied-Options`; three jobs to one profile came out `done` in the order they came in; a
  profile that was added while the server was running got its worker; a printer that is not there
  left the job `queued` with a growing wait; the server was killed and started again and the
  waiting jobs were still there; a waiting job was cancelled; a job of another client was `403`;
  a body that is not a PDF was `415`; an option that is not known was `400`. 14 integration tests.
  **Still open: the run on a real Windows** with the *Microsoft Print to PDF*, where the backend
  is SumatraPDF and not the fake one that writes the document into a folder.

#### S06 — Client core (CLI): discover, pair, upload — **DONE, PASSED on two machines**
- **Read:** §3.4, §5.2, §5.8.
- **Write:** `crates/rusty-client/src/{discovery.rs,pairing.rs,api_client.rs,config.rs}`, a `cli` mode (`discover`, `pair`, `profiles`, `send <file>`).
- **Specification:** UDP discovery + manual IP, certificate fingerprint pinning, token storage, multi-server config, `send` uploads a file to a profile and prints the returned position.
- **Acceptance:** `rusty-client cli pair` + `send file.pdf` results in a printed document on the server.
- **Verify:** integration tests against the real server code with the fake backend; manual test across two PCs.
- **Do not:** touch Windows printers.
- **Status (2026-12-17): the acceptance is met, and it was proven on two real Windows machines
  over a real network.** The last run of the client says `the result is: PASSED`: the pairing,
  the pinning of the certificate, the reading of the profiles, the refusal of a document that
  is not a PDF, the refusal of a wrong PIN, the sending, the state of the job going to `done`,
  and the refusal of a server whose certificate is not the one that is pinned. The print
  really came out on the other machine: `printed.pdf`, 601628 bytes, `%PDF-1.7`,
  `Microsoft: Print To PDF`.
  **Still open: the discovery between two different networks.** The address of the server was
  a public address of a tunnel, so the two machines were not in the same network, and a
  broadcast datagram does not go out of the network of the machine. It is not a bug and no
  setting makes it work. The client tries the global broadcast address, the loopback, and the
  address of the server as a unicast probe. The discovery is proven on the same machine, and
  it needs two machines in the same network to be proven over the network.
  The duplex on a real printer is still open as well; every printer of the test machine
  reports one way of printing, so the software cannot answer it.

---

#### S02b — Plan C spike (GATE — **the replacement for S02**) — **PASSED 2026-12-17**
- **Goal:** prove that a local printer with the *Microsoft Print To PDF* driver on a **file port**
  writes a PDF into the client spool, that the service can pick it up without losing it, and that
  the print options can travel next to it.
- **Read:** §3.3, §5.1, §5.4, §5.5, §5.6, `docs/DECISIONS.md` D-007.
- **Write:** `crates/rusty-client/src/bin/spike_c.rs`, `tools/spike-c/*.ps1`, `docs/SPIKE-C-RESULTS.md`.
- **Specification:**
  - A tiny watcher on the spool folder that logs every file it sees, how it decided the file was
    complete (exclusive open, stable size, rename) and how it moved it.
  - PowerShell scripts that install the file port and the printer, set the DEVMODE, print a
    multi-page Word document, a browser page and an image, and read back the DEVMODE.
  - **The human** runs everything on Windows 10 and Windows 11 and sends the logs.
- **`docs/SPIKE-C-RESULTS.md` must answer:**
  1. Does the *Microsoft Print To PDF* driver write straight to the file path, without the "Save Print Output As" dialog?
  2. Which pickup pattern the driver allows: rename, exclusive open, or neither?
  3. Do two jobs in a row arrive intact and separated (M1)?
  4. Can the DEVMODE of the printer be read and written, and does it survive a reboot (M8, M5)?
  5. Does the PDF contain the paper, the orientation and the colour the user chose (M4)?
  6. What happens on Windows 11, where the driver and the spooler differ (M6)?
- **Acceptance:** a document printed from Word and from a browser on Win10 **and** Win11 arrives
  intact in `spool/`, twice in a row, with the options the client asked for. S03–S12 stay blocked
  until this passes.
- **Do not:** touch the server.

#### S07 — Client service: the spool watcher + printer install
- **Read:** §5.5, §5.6, `docs/SPIKE-C-RESULTS.md`, `docs/DECISIONS.md` D-007.
- **Write:** `crates/rusty-client/src/{spool_watcher.rs,installer.rs,uploader.rs,service.rs}`.
- **One printer per profile:** the client installs one Windows printer per profile, each with its
  own folder `<spool>\<profile_id>\` and its own file port, so the user chooses the destination by
  choosing the printer and the watcher always knows the profile of a document.
- **Specification:** implement exactly what S02b proved: the installer creates the file port and the *Microsoft Print To PDF* printer and locks the DEVMODE; the watcher picks the file up safely (§5.5, exclusive open + stable size, or rename) and moves it to `spool\<profile_id>\job-<id>.pdf`; the uploader sends the PDF with the `X-Options` header and retries with backoff; Windows Service mode (`service install|uninstall|run`) plus a console mode. CLI: `install-profile <server> <profile> --name "..."`, `remove-profile`.
- **Acceptance:** after `install-profile`, the printer appears in Devices and Printers; printing from Word and a browser on Win10 and Win11 produces a PDF on the server, with the options the client asked for. With two profiles installed, the two printers write into two different folders and each document reaches the right profile.
- **Verify:** unit tests for validation + manual E2E on Win10 and Win11.
- **Do not:** build a UI; do not accept any helper command outside §5.6.
- **Status (2026-12-24):** the code is done. `crates/rusty-client/src/{spool_watcher.rs,installer.rs,
  uploader.rs,service.rs,installed.rs,commands_s07.rs,windows_service.rs}` are written, the whole
  workspace is green (277 tests, `cargo fmt` clean, `cargo clippy -- -D warnings` clean on Linux
  **and** on `x86_64-pc-windows-gnu`), and there are 8 end-to-end tests of S07 against a real
  server of the product.

  **The acceptance on a real Windows passed on 2026-12-28.** The printer shows in *Devices and
  Printers*, a print from a browser and from Word comes out of the printer of the server as
  paper, on Windows 10 and on Windows 11, and the run reports every item of the acceptance as
  proved or not proved, with the proof. The package that does this is
  `/home/ubuntu/azalea-projects/s07-two-pc.zip`: `pc1-choose.cmd` for the real printer of the
  person, `pc2-manual.cmd` for the print by hand.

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
- **Read:** §5.1 (admin namespace), §5.3, `docs/GUI-DESIGN.md`.
- **Write:** `crates/rusty-server/src/{tray.rs,admin_api.rs}`, `admin-ui/{index.html,app.js,style.css}`, embedding code.
- **Specification:** tray icon (open admin, status, quit), autostart toggle; admin UI: detected printers → "create profile", profile list (rename, enable/disable, defaults), PIN set/clear, paired clients (revoke), **live queue per profile** (cancel, retry), recent history. Localhost-only.
- **Acceptance:** a non-technical admin can create two profiles from two printers, set a PIN, and see/cancel jobs without touching a terminal.
- **Verify:** API handler tests + manual UI test.
- **Do not:** use a build-step frontend framework.

**The decisions of 2026-12-28 (`docs/GUI-DESIGN.md`, D-001 to D-007):**

- The **PIN is per profile**, not for the server. The old PIN of the server stays in the
  database so an old client keeps working, but nothing asks for it any more.
- A profile that is **disabled cannot be installed** on a client. The client sees it and it
  says so. A profile that is already installed keeps its printer, but a job for it is
  refused, and it works again when the profile is enabled.
- The **name of a profile is unique** (compared without the case) and **a printer cannot be
  in two profiles**. Both are checked when a profile is made and when the printer is changed.
- The **tray** of both programs: the list of the profiles with a dot for the state, the queue
  of a profile when it is clicked, the properties of a printer on the client side, the
  dashboard, close to the tray, and exit for good.
- The **dashboard** is plain HTML and CSS, written by hand, embedded in the binary. No build
  step, no framework.
- **The data is kept**: the profiles of the server and the servers and the printers of the
  client survive a close of the program.

#### S10 — Client tray UI
- **Read:** §3.4, §5.9.
- **Write:** `crates/rusty-client/src/tray/**`.
- **Specification:** tray icon; windows/menus for: add server (scan list + manual IP), PIN entry, profile picker with editable local printer name, list/remove installed printers; toast notifications from the event stream ("Waiting in queue #3", "Printing", "Done", errors); autostart at logon.
- **Acceptance:** a non-admin user can pair, install `rusty-printer <profile>`, print from Word and see the queue toast, without UAC prompts.
- **Verify:** manual test on Win10 and Win11.
- **Do not:** duplicate logic that belongs in the service.

#### S10b — Client-managed print properties (BL-016)
- **Read:** §3.3, §3.4, §5.4, §5.5, §5.6, §5.9, `docs/GUI-DESIGN.md`.
- **Write:** `crates/rusty-proto/src/options.rs`, `crates/rusty-server/src/{api.rs,backend/sumatra.rs}`, `crates/rusty-client/src/{commands_s07.rs,control_api.rs,installed.rs,print_watcher.rs,tray.rs}`, `crates/rusty-client/client-ui/{index.html,app.js,style.css}`, `docs/GUI-DESIGN.md`, `docs/DECISIONS.md`, `handoff/DECISIONS.md`, `handoff/BACKLOG.md`, `handoff/CHANGELOG.md`, `handoff/HANDOFF.md`, `docs/PROGRESS.md`.
- **Specification:** each installed client profile has persisted Rusty Printer-managed print defaults. The profile action in the client tray and an installed-printer card open an in-app Properties editor; keep the Windows printer Properties dialog as a separate fallback. The settings flow through `X-Options` and are honored by both the dashboard watcher and Windows Service. Support copies, simplex/duplex, color/grayscale, paper, orientation, and all/odd/even page selection. Do not expose print quality as managed while the SumatraPDF command-line backend cannot set it; explain the limitation.
- **Acceptance:** saved settings survive restart and are used by jobs from either client watcher; older installed-printer records and older requests remain readable; malformed settings are rejected; Sumatra command construction covers odd/even; quality limitations and the Windows fallback are explicit. Manual UI and print verification on Windows 10/11 is required.
- **Verify:** targeted `cargo test -p rusty-proto -p rusty-client -p rusty-server`, workspace build/test, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and Windows GNU cross-check. On non-Windows, mark **WAITING FOR MANUAL TEST** until Win10/11 UI and print tests run.
- **Do not:** change Windows printer installation/removal, add per-job settings UI, alter server profile defaults, add dependencies, or claim quality control through the client virtual printer.

#### S10c — Windows tray menu event dispatch fix (BL-018)
- **Read:** §4, S09, S10, `crates/rusty-tray/src/lib.rs`.
- **Write:** `crates/rusty-tray/Cargo.toml`, `crates/rusty-tray/src/lib.rs`, `Cargo.lock`, `docs/DECISIONS.md`, `handoff/DECISIONS.md`, `handoff/BACKLOG.md`, `handoff/CHANGELOG.md`, `handoff/HANDOFF.md`, `docs/PROGRESS.md`.
- **Specification:** run a Windows message pump on the same thread that creates the tray icon, while continuing to process tray/menu events and menu refreshes. Attach the initial menu when building the icon so it is available as soon as the icon appears. The shared tray serves both Client and Server.
- **Acceptance:** right-clicking either Windows tray icon opens its menu; Dashboard, profile, and Exit actions are delivered; rebuilding profile entries does not disable the menu.
- **Verify:** `cargo test --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and Windows GNU cross-check. Mark **WAITING FOR MANUAL TEST** until right-click and menu actions are exercised in both packaged apps on Windows 10/11.
- **Do not:** change the menu actions or application behavior beyond making the existing native menus responsive.

---

### MILESTONE M5 — Packaging & hardening

#### S11a — Console-free Windows GUI launchers and portable packages
- **Read:** §3.2, §4, §5.9.
- **Write:** `Cargo.toml`, `crates/rusty-server/Cargo.toml`, `crates/rusty-server/src/bin/rusty-server-gui.rs`, `crates/rusty-client/Cargo.toml`, `crates/rusty-client/src/bin/rusty-client-gui.rs`, `tools/s09/make-package.sh`, `tools/s09/README-WINDOWS.md`.
- **Specification:** add separate Windows GUI-subsystem launchers for the existing server and client desktop experiences. Each launcher starts the existing console binary without creating or inheriting a console and sends its output to the application's log. The existing CLI binaries keep their console behavior. The portable server/client ZIPs include each GUI launcher and its matching console binary; the server ZIP also includes SumatraPDF and its license. The client Windows Service remains a separate background process.
- **Acceptance:** on clean Windows 10 and Windows 11, launching either packaged GUI launcher shows no CMD window; the corresponding tray/dashboard works; closing the shell that launched it does not stop the app; the CLI binaries still print command output.
- **Verify:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and a Windows cross-check. Mark **WAITING FOR MANUAL TEST** until the launch/close behavior is run on real Win10 and Win11.
- **Do not:** add installers, autostart registration, or change the Windows Service behavior; those remain S11.

#### S11b — Server Windows Service and separate interactive tray (BL-017, stage 1)
- **Read:** §3.2, §4, §5.1, §5.9, S09, S11a, `crates/rusty-client/src/windows_service.rs`.
- **Write:** `BLUEPRINT.md`, `docs/DECISIONS.md`, `docs/GUI-DESIGN.md`, `docs/PROGRESS.md`, `handoff/SCOPE.md`, `handoff/DECISIONS.md`, `handoff/BACKLOG.md`, `handoff/CHANGELOG.md`, `handoff/HANDOFF.md`, `Cargo.lock`, `crates/rusty-server/Cargo.toml`, `crates/rusty-server/src/{admin_api.rs,config.rs,lib.rs,main.rs,server.rs,tray.rs,windows_service.rs}`, `crates/rusty-server/src/bin/rusty-server-gui.rs`, `crates/rusty-server/tests/**`.
- **Specification:** add Windows Service install/uninstall/start/stop/status/run commands; installation registers automatic startup and pins the existing Server data directory into the service command line (with an explicit `--data-dir` override), so installing the service does not silently switch to a fresh database. The Service owns the HTTPS API, localhost admin API/dashboard endpoint, discovery, queue, and print workers; it does not create a tray or open a browser. Keep the existing console `serve` experience available. Make the GUI launcher a separate user-session tray/dashboard process that connects to the running service and preserves the existing Dashboard, profile, and Exit actions. Do not change the network protocol or database schema. On non-Windows, service commands return an explicit unsupported-platform error.
- **Acceptance:** on Windows 10/11, the Server Service starts at machine boot without login and accepts/prints a Client job; stopping it through the Service Control Manager is graceful. After user login, the separate tray process shows its icon and existing menu actions control the service-backed Server. The Client Service remains unchanged and can continue printing before login.
- **Verify:** targeted Server tests, workspace tests, format/Clippy checks, and Windows GNU cross-check. On this non-Windows host, mark **WAITING FOR MANUAL TEST** until a real boot-before-login print and post-login tray run are verified on Windows 10/11.
- **Do not:** add tray Settings or dashboard theme controls (S11c/BL-019); change the Client Service, network API, database schema, or printer protocol; claim pre-login printer access without a real Windows run.

#### S11c — Tray Settings for autostart (BL-017, stage 2; not started)
- **Read:** §4, S09, S10, S11b, `docs/GUI-DESIGN.md`.
- **Write:** `BLUEPRINT.md`, `docs/DECISIONS.md`, `docs/GUI-DESIGN.md`, `docs/PROGRESS.md`, `handoff/DECISIONS.md`, `handoff/BACKLOG.md`, `handoff/CHANGELOG.md`, `handoff/HANDOFF.md`, `crates/rusty-tray/src/lib.rs`, `crates/rusty-server/src/{admin_api.rs,tray.rs,windows_service.rs}`, `crates/rusty-client/src/{control_api.rs,tray.rs,windows_service.rs}`, `crates/rusty-server/admin-ui/**`, `crates/rusty-client/client-ui/**`.
- **Specification:** add a Settings action to both tray context menus. Settings distinguishes automatic Windows Service startup at boot from tray-app startup at user login, reports actual Windows state, and enables/disables the agreed startup behavior without duplicate entries. Surface privilege failures instead of reporting a false success. Theme controls are tracked separately in BL-019.
- **Acceptance:** both apps can be configured through Settings to start their print service at boot and their tray after login; the displayed state matches Windows; enabling/disabling is idempotent and survives restart. Verify on Windows 10/11.
- **Verify:** targeted and workspace tests, format/Clippy checks, Windows cross-check, and manual Windows startup tests. This step must not start until S11b is complete and the human explicitly requests it.
- **Do not:** implement dashboard themes or unrelated settings.

#### BL-019 — Dashboard light/dark themes (approved follow-up)
- **Read:** §0, §4, `docs/GUI-DESIGN.md`, both dashboard HTML/CSS/JavaScript files.
- **Write:** `BLUEPRINT.md`, `docs/DECISIONS.md`, `docs/GUI-DESIGN.md`, `docs/PROGRESS.md`, `handoff/SCOPE.md`, `handoff/DECISIONS.md`, `handoff/BACKLOG.md`, `handoff/CHANGELOG.md`, `handoff/HANDOFF.md`, `crates/rusty-server/admin-ui/{index.html,app.js,style.css}`, `crates/rusty-client/client-ui/{index.html,app.js,style.css}`.
- **Specification:** add an accessible light/dark switch to each dashboard. Apply the selection immediately and persist it in that dashboard origin's browser `localStorage`; on reload, restore only recognized values and otherwise use the current dark appearance. Keep each dashboard's existing dark appearance unchanged. Do not add a backend setting, account sync, framework, or dependency.
- **Acceptance:** both dashboards can switch between light and dark; selection persists after reload in the same browser origin; the control exposes its purpose and current state accessibly. Storage failures are shown to the user and do not break dashboard operation.
- **Verify:** `node --check` for both dashboard scripts, `cargo test --workspace`, and `cargo fmt --all -- --check`. On this non-Windows host, mark **WAITING FOR MANUAL TEST** until both dashboards are visually checked and persistence is confirmed in a browser.
- **Do not:** change print behavior, backend settings, tray menus, Windows Services, or the S11c autostart work.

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
| 14 | Two profiles installed on one client: each printer writes into its own folder and reaches its own profile | ☐ | ☐ |
| 15 | Upgrade keeps config/DB/token | ☐ | ☐ |

---

## 7. Post-v1 backlog (do not start without instruction)

1. Linux client (a CUPS backend or `lpadmin` script that forwards to the same server API).
2. Quotas, per-user reports, follow-me printing.
3. macOS, Android, iOS clients.
4. Cross-subnet discovery (mDNS reflector / unicast).
5. Per-profile PIN or per-client profile permissions.
6. Code signing, auto-update.
7. Replace SumatraPDF with an in-process renderer (PDFium + GDI) if needed.
8. Encrypted-at-rest spool, admin UI login for remote admin.

*End of BLUEPRINT.md.*
