# HANDOFF

> Live file. Always reflects the CURRENT state. History lives in CHANGELOG.md.

- Last updated: 2026-12-16 14:10 by Hermes Agent
- Branch: `main` | Last commit: `8c56b68` (feat(ipp): the minimal IPP codec, BL-002) — working tree clean
- Build/test state: green — `cargo build --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (33 tests in `rusty-ipp`) and `cargo check --workspace --target x86_64-pc-windows-msvc` all pass

## In progress

(nothing — S00 and S01 are done, S02 is not started)

## Next steps (ordered, concrete)

1. **BL-003 (S02 — loopback spike, GATE).** Nothing else starts before this passes.
   - Write `crates/rusty-client/src/bin/spike.rs`: a tiny HTTP listener on `127.0.0.1:47633`
     implementing Get-Printer-Attributes, Validate-Job and Print-Job. Print-Job saves the body to
     `spool/` and logs the HTTP headers, the operation, the attributes, `document-format` and a
     hex dump of the first bytes.
   - Write `tools/spike/*.ps1`: one script per install method of BLUEPRINT §5.6, with the exact
     commands and clear output.
   - Write `docs/SPIKE-RESULTS.md` with the six answers BLUEPRINT S02 asks for.
   - The human runs the scripts on Windows 10 and Windows 11 and pastes the evidence. Do not
     invent a Windows result.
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
- Test printer for every print test on the server: **Microsoft Print to PDF** (no paper needed).

## Blocked / questions for user

- S02 needs the human to run the spike scripts on Windows 10 and Windows 11 and paste the evidence.

## Anomalies

- none

## Recent handoffs (last 5)

| Time | From | To | Note |
|---|---|---|---|
| 2026-12-16 14:10 | Hermes Agent | Hermes Agent | S01 done: the IPP codec, 33 tests green |
| 2026-12-16 13:30 | (start) | Hermes Agent | Repo created, S00 scaffold + handoff structure written |
