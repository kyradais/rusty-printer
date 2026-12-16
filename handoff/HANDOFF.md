# HANDOFF

> Live file. Always reflects the CURRENT state. History lives in CHANGELOG.md.

- Last updated: 2026-12-16 15:40 by Hermes Agent
- Branch: `main` | Last commit: `42527ad` (feat(client): the S02 loopback IPP spike, BL-003) — working tree clean
- Build/test state: green — `cargo build --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (41 tests) and `cargo check --workspace --target x86_64-pc-windows-msvc` all pass

## In progress

**BL-003 (S02 — the loopback spike).** The tooling is written and tested on Linux. The step is
**WAITING FOR THE HUMAN**: the Windows runs are still to be done.

Done: the listener `crates/rusty-client/src/bin/spike.rs`, its 8 integration tests, six PowerShell
scripts in `tools/spike/`, and `docs/SPIKE-RESULTS.md` with the six questions laid out.

## Next steps (ordered, concrete)

1. **BL-003 (S02 — loopback spike, GATE).** Nothing else starts before this passes.
   - The human starts the spike on a Windows machine:
     `cargo run -p rusty-client --bin spike -- --port 47633 --spool .\spool --log .\spike\spike.log`
   - Then, in an elevated PowerShell in `tools/spike/`: `check-prerequisites.ps1`, then the four
     install methods of BLUEPRINT §5.6, one per script, in the order 1, 2, 3, 4.
   - Then print from Word and from a browser, and read the tail of `spike.log`.
   - Paste the output into `docs/SPIKE-RESULTS.md` — the six questions are already laid out there.
     Do not invent a Windows result.
   - The decision between (a) advertise PDF, (b) convert (S02b) and (c) Plan B/C of §5.7 waits
     for those answers.
   - Repeat on Windows 10 **and** Windows 11.
2. BL-004 (S03) stays `PROPOSED` until the human approves it and until S02 passes.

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
- **The check that matters for a printer is the port monitor, not the printer.** A printer on a
  Standard TCP/IP port in RAW mode looks perfect in `Get-Printer` and never receives anything,
  because the spooler writes raw bytes while the listener speaks HTTP. Only a port whose monitor
  is `Internet Port` works. `run-spike.ps1` checks that.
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

- S02 needs the human to run the spike scripts on Windows 10 and Windows 11 and paste the evidence.
  Until then the six questions of `docs/SPIKE-RESULTS.md` stay unanswered, and no Windows result
  may be written down.

## Anomalies

- none

## Recent handoffs (last 5)

| Time | From | To | Note |
|---|---|---|---|
| 2026-12-16 15:40 | Hermes Agent | Hermes Agent | S02 tooling done: the spike, 6 scripts, the results sheet; 41 tests green |
| 2026-12-16 14:10 | Hermes Agent | Hermes Agent | S01 done: the IPP codec, 33 tests green |
| 2026-12-16 13:30 | (start) | Hermes Agent | Repo created, S00 scaffold + handoff structure written |
