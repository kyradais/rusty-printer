# DECISIONS

Technical decisions for rusty-printer. Newest first. Never deleted — superseded decisions are
marked `SUPERSEDED by D-xxx`. The BLUEPRINT §4 table is the source; this file records the
reasoning and the answers the human gave.

## D-001 Language: Rust
- Date: 2026-12-16 | By: agent (proposed, human not yet asked) | Status: PROPOSED
- Context: BLUEPRINT §4 D1 offers Rust (workspace) with a C#/.NET 8 fallback if Win32 work blocks progress.
- Decision: Rust, workspace with crates `rusty-proto`, `rusty-ipp`, `rusty-server`, `rusty-client`.
- Rejected alternatives: C#/.NET 8 — better Win32 interop, but no cross-platform dev/CI story and a
  worse fit for a pure-Rust IPP codec.
- Impact: the whole workspace is Rust; Windows-only code lives behind `#[cfg(windows)]` with
  cross-platform fakes.
- Open: the human has not confirmed D1–D4 yet.

## D-002 Project identity: new project, no reuse of rustility-printer
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: the earlier `rustility-printer` project (a different design: IPP/IPPS bridge for driverless
  clients) is abandoned. `rusty-printer` is a fresh project.
- Decision: `rusty-printer` starts from an empty repo. No code, no crates and no docs are copied from
  `rustility-printer`. BLUEPRINT.md is the only carried-over artifact.
- Rejected alternatives: copying the IPP codec or the spike harness — the crate names, the crate set and
  the architecture differ, so a copy would carry dead weight and mislead the next agent.
- Impact: the repo history starts here; `../rustility-printer` is out of scope for every agent.

## D-003 License: Apache-2.0 (proposed)
- Date: 2026-12-16 | By: agent (proposed) | Status: PROPOSED
- Context: BLUEPRINT §4 D2 suggests Apache-2.0. SumatraPDF is GPLv3 but is invoked as a separate
  process, never linked, so it does not infect the license of this project.
- Decision: Apache-2.0 for the workspace.
- Rejected alternatives: none recorded yet.
- Impact: `LICENSE` file added when the human confirms.
