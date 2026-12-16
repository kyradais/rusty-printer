# BACKLOG

ID format: BL-001, BL-002, ... (never reused). Mirrors the BLUEPRINT §6 step roadmap.
Type: FEATURE | BUGFIX | DEBT | DOCS
Priority: P0 (critical) P1 P2 P3

| ID | Type | Prio | Title | Step | Status | Owner | Updated |
|---|---|---|---|---|---|---|---|
| BL-001 | FEATURE | P1 | Workspace scaffold | S00 | DONE | Hermes Agent | 2026-12-16 |
| BL-002 | FEATURE | P1 | `rusty-ipp`: minimal IPP codec | S01 | READY | - | 2026-12-16 |
| BL-003 | FEATURE | P0 | Loopback IPP spike (GATE) | S02 | READY | - | 2026-12-16 |
| BL-004 | FEATURE | P1 | PrintBackend, printer list, SumatraPDF printing | S03 | PROPOSED | - | 2026-12-16 |
| BL-005 | FEATURE | P1 | Server core: config, DB, TLS, pairing | S04 | PROPOSED | - | 2026-12-16 |
| BL-006 | FEATURE | P1 | Server job intake, queue, workers | S05 | PROPOSED | - | 2026-12-16 |
| BL-007 | FEATURE | P1 | Client core (CLI): discover, pair, upload | S06 | PROPOSED | - | 2026-12-16 |
| BL-008 | FEATURE | P1 | Client service: loopback IPP + printer install | S07 | PROPOSED | - | 2026-12-16 |
| BL-009 | FEATURE | P2 | Events, queue position, notifications, cancel | S08 | PROPOSED | - | 2026-12-16 |
| BL-010 | FEATURE | P2 | Server tray + admin web UI | S09 | PROPOSED | - | 2026-12-16 |
| BL-011 | FEATURE | P2 | Client tray UI | S10 | PROPOSED | - | 2026-12-16 |
| BL-012 | FEATURE | P3 | Installers & autostart | S11 | PROPOSED | - | 2026-12-16 |
| BL-013 | FEATURE | P3 | End-to-end test matrix & docs | S12 | PROPOSED | - | 2026-12-16 |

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
- Status history: 2026-12-16: READY

### BL-003 Loopback IPP spike (S02) — GATE
- Description: tiny IPP listener on `127.0.0.1:47633` (Get-Printer-Attributes, Validate-Job, Print-Job), PowerShell scripts for every install method in §5.6, document-format experiments.
- Done criteria: a document printed from Word and from a browser on Win10 and Win11 arrives intact in `spool/`; `docs/SPIKE-RESULTS.md` answers the 6 questions of BLUEPRINT S02.
- Related files: `crates/rusty-client/src/bin/spike.rs`, `tools/spike/*.ps1`, `docs/SPIKE-RESULTS.md`
- Notes: GATE — BL-004 onward do not start before this passes. No Windows answer may be guessed.
- Status history: 2026-12-16: READY

### BL-004 PrintBackend, printer list, SumatraPDF printing (S03)
- Description: `PrintBackend` trait, `SumatraBackend`, `FakePrintBackend`, PowerShell printer listing, `rusty-cli print`/`printers`.
- Done criteria: `rusty-cli print --printer "Microsoft Print to PDF" file.pdf` produces a PDF; duplex/copies verified manually.
- Related files: `crates/rusty-server/src/backend/**`, `crates/rusty-server/src/bin/rusty-cli.rs`
- Status history: 2026-12-16: PROPOSED
