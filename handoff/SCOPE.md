# SCOPE

Last changed: 2027-01-01 | Approved by: human

## Goal

`rusty-printer` lets any Windows application print to a printer attached to another PC, with no
vendor driver on the client. A `rusty-server` on the printer PC exposes HTTPS API + job queue;
a `rusty-client` on the user PC installs a local Windows printer and forwards jobs.

## In-scope (v1)

- `rusty-server`: profiles (one per physical printer), per-profile FIFO queue with one worker
  each, HTTPS API, PIN pairing + bearer tokens, self-signed TLS with client-pinned fingerprint,
  SQLite storage, SumatraPDF print backend, tray + localhost-only admin web UI, UDP discovery.
- `rusty-client`: UDP discovery / manual IP, PIN pairing, token storage, multi-server config,
  loopback IPP listener on `127.0.0.1`, local Windows printer install/remove, uploader with retry,
  control API + tray toasts.
- Minimal IPP codec (RFC 8010 subset) in `rusty-ipp`.
- Shared API types in `rusty-proto`.
- Separate console-free Windows GUI launchers and portable ZIP packages for the server and client desktop tray/dashboard, while retaining the existing console CLI binaries.
- `rusty-server` runs its API, queue, and print workers as an automatic Windows Service; its dashboard and tray run separately in the logged-in user's session. `rusty-client` continues to use its existing automatic Windows Service for printing before login.
- Both Windows tray menus have an explicit **Exit** action, distinct from closing the dashboard: server Exit stops the running server service; client Exit stops the running client application.
- Client print Properties are managed by Rusty Printer per installed profile, with the Windows printer Properties dialog retained as a separate fallback. Supported options are copies, sides, color, paper, orientation, and odd/even pages; quality remains unavailable through the current SumatraPDF command-line backend.
- Both dashboards have an accessible light/dark theme switch; the choice is stored per browser origin in `localStorage`.
- Windows 10/11 as the only supported client platform. Server dev on Linux via the fake backend.

## Out-of-scope (do not work on)

- Quotas, billing, follow-me printing, per-user reports.
- AD/LDAP integration.
- Cross-subnet discovery (mDNS reflector / unicast).
- macOS, iOS, Android clients. Linux client.
- Scanning.
- Code signing, auto-update.
- Any post-v1 backlog item in BLUEPRINT §7 without explicit instruction, except the explicitly approved server Windows Service work in BL-017/S11b and dashboard themes in BL-019.

## Technical constraints

- Rust workspace; crates `rusty-proto`, `rusty-ipp`, `rusty-server`, `rusty-client`.
- Async: `tokio`. HTTP: `axum`/`hyper`; client `reqwest` (rustls). TLS: `rustls` + `rcgen`.
  DB: `rusqlite` (bundled, WAL). Config: `serde` + `toml`. Logging: `tracing`.
- No new dependency without recording the reason in `docs/DECISIONS.md`.
- `cargo fmt` and `cargo clippy -- -D warnings` must be clean before a step counts as done.
- No `unwrap()`/`expect()` on any path that handles external input.
- Windows-only code under `#[cfg(windows)]`; every Windows-facing trait has a cross-platform fake.
- Network input is untrusted: parsers return `Err`, never panic.
- Ports 47631 (API TCP), 47632 (discovery UDP), 47633 (client loopback IPP TCP). Never 631.
- Server data in `%ProgramData%\RustyPrinter\server\`, client data in `%ProgramData%\RustyPrinter\client\`.
- Spool file names are `job-<id>.bin`, never derived from user input.
- Never log tokens, PINs or document contents.

## Scope change procedure

1. An agent that finds a need outside scope writes it in `handoff/BACKLOG.md` as `PROPOSED` with a reason.
2. The agent tells the user. No work before approval.
3. After the user agrees: update this file, record in `handoff/DECISIONS.md` and `handoff/CHANGELOG.md`.
