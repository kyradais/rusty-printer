# DECISIONS

Technical decisions for rusty-printer. Newest first. Never deleted — superseded decisions are
marked `SUPERSEDED by D-xxx`. The BLUEPRINT §4 table is the source; this file records the
reasoning and the answers the human gave.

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
- Decision: API 47631 (TCP), discovery 47632 (UDP), client loopback IPP 47633 (TCP). All configurable.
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
