# HANDOFF

> Live file. Always reflects the CURRENT state. History lives in CHANGELOG.md.

- Last updated: 2026-12-16 13:30 by Hermes Agent
- Branch: `main` | Last commit: `af60922` (docs: CLAUDE.md pointer) — the S00 scaffold is `0f1b188`; working tree clean
- Build/test state: green — `cargo build --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` all pass

## In progress

(nothing — the S00 scaffold is complete, the next step is not started)

## Next steps (ordered, concrete)

1. **BL-002 (S01 — `rusty-ipp`: minimal IPP codec).** Implement `crates/rusty-ipp/**`:
   `parse(bytes) -> Result<(IppMessage, &[u8])>`, `encode(&IppMessage) -> Vec<u8>`, message layout
   `version(2) · operation/status(2) · request-id(4) · attribute groups · 0x03 · document data`.
   Value tags: integer, boolean, enum, octetString, dateTime, resolution, rangeOfInteger, collections,
   text/name (with and without language), keyword, uri, uriScheme, charset, naturalLanguage,
   mimeMediaType. Helpers `ok_response` / `error_response` add `attributes-charset` and
   `attributes-natural-language`. Hard limits on attribute count, collection depth and value length.
   Golden files under `crates/rusty-ipp/tests/golden/`. Verify: `cargo test -p rusty-ipp` plus a short
   proptest/fuzz run. Do not add networking or async dependencies.
2. **BL-003 (S02 — loopback spike, GATE).** Only after BL-002. See `docs/PROGRESS.md`.
3. BL-004 (S03) stays `PROPOSED` until the human approves it and until S02 passes.

## Easily missed context

- This project is **fresh**. `../rustility-printer` is an abandoned, different design — do not read it
  as a reference implementation and do not copy from it (`handoff/DECISIONS.md` D-002).
- The BLUEPRINT open decisions **D1 (language), D2 (license), D3 (ports), D4 (server as service)** are
  still unconfirmed by the human. The workspace assumes Rust / Apache-2.0 / 47631-47633 / tray-first.
  Ask before the step that depends on them.
- The dev machine is **Linux**. Windows-only code must compile for `x86_64-pc-windows-msvc`:
  `cargo check --workspace --target x86_64-pc-windows-msvc`. The step is then marked
  "WAITING FOR MANUAL TEST" and the human runs it on Windows.
- The human owns every Windows measurement. Never guess a Windows result; write `UNVERIFIED`.
- Test printer for every print test on the server: **Microsoft Print to PDF** (no paper needed).

## Blocked / questions for user

- D1–D4 in BLUEPRINT §4 need a yes/no from the human (see `docs/PROGRESS.md` "Open issues").
- S02 needs the human to run the spike scripts on Windows 10 and Windows 11 and paste the evidence.

## Anomalies

- none

## Recent handoffs (last 5)

| Time | From | To | Note |
|---|---|---|---|
| 2026-12-16 13:30 | (start) | Hermes Agent | Repo created, S00 scaffold + handoff structure written |
