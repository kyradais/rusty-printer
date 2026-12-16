# AGENTS.md

> Read this first. Then read `handoff/HANDOFF.md`. Only then start working.

## Project

**rusty-printer**: let any Windows application print to a printer attached to another PC, with no
vendor driver on the client. A `rusty-server` on the printer PC owns the job queue and prints with
normal Windows printing; a `rusty-client` on the user PC installs a local Windows printer and
forwards jobs to the server.
Stack: Rust (stable, see `rust-toolchain.toml`), workspace with crates prefixed `rusty-`.
License: Apache-2.0 (proposed, see `docs/DECISIONS.md`).
General status: **scaffold only** — design complete, no feature code yet.

The authoritative technical specification is `BLUEPRINT.md`. It is the single source of truth for
architecture, conventions and the step roadmap. `handoff/` records *process and state*; when the two
disagree on a technical matter, `BLUEPRINT.md` wins and the other doc is corrected.

## Read order (mandatory every new session)

1. `AGENTS.md` (this file)
2. `handoff/HANDOFF.md` — current status and next steps
3. `handoff/SCOPE.md` — work boundaries
4. `handoff/BACKLOG.md` — the queue (mirrors the BLUEPRINT step roadmap)
5. `WORKFLOW.md` — process and definition of done
6. `handoff/DECISIONS.md` — read when touching architecture
7. `BLUEPRINT.md` — technical spec; read §0, §4 and only the assigned step block

## Commands

All commands run from the workspace root.

| Purpose | Command | Status |
|---|---|---|
| Build | `cargo build --workspace` | verified |
| Test | `cargo test --workspace` | verified |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | verified |
| Format | `cargo fmt --all -- --check` | verified |
| Windows cross-check | `cargo check --workspace --target x86_64-pc-windows-msvc` | UNVERIFIED (target not installed on this host) |

"UNVERIFIED" means the command has not been executed successfully in this repo. Do not claim otherwise.

## Code map

- `BLUEPRINT.md` — full technical spec (architecture, IPP subset, schema, step roadmap).
- `crates/rusty-proto/` — shared types: API DTOs, job states, error codes, constants (scaffolded).
- `crates/rusty-ipp/` — minimal IPP codec (scaffolded).
- `crates/rusty-server/` — server binary: config, SQLite, HTTPS API, queue/workers, PrintBackend, tray, admin UI (scaffolded).
- `crates/rusty-client/` — client binaries: service (loopback IPP, uploader, installer) and tray (scaffolded).
- `admin-ui/` — vanilla HTML/JS/CSS admin frontend, no build step (planned).
- `tools/` — spike scripts (PowerShell), sample files (planned).
- `docs/` — PROGRESS, SPIKE-RESULTS, DECISIONS, guides.
- `handoff/` — the process files.

## Hard rules (never violate)

1. **One STEP per session.** The BLUEPRINT roadmap (§6) defines the units of work. Do not start the
   next step without an explicit instruction from the human (BLUEPRINT §0.2).
2. Work only on what is in `handoff/SCOPE.md` and `handoff/BACKLOG.md`. New ideas go to BACKLOG as
   `PROPOSED`, never implemented directly. Only the human promotes `PROPOSED` to `READY`.
3. Only modify the files listed under **Write** in the step block of BLUEPRINT.md. Anything else goes
   to `docs/PROGRESS.md` under "Deviations" with the reason.
4. Never delete or rewrite an earlier step's work unless a bug blocks the acceptance criteria; record
   it in `docs/PROGRESS.md`.
5. Every change is logged in `handoff/CHANGELOG.md` in the same session; `handoff/HANDOFF.md` is
   updated after each completed task, not only at session end.
6. No new dependency without recording the reason in `docs/DECISIONS.md`.
7. Network input is untrusted: every parser returns `Err` on malformed input and never panics. No
   `unwrap()`/`expect()` on any path that handles external input.
8. Windows-only code under `#[cfg(windows)]`; every Windows-facing trait has a cross-platform fake.
9. Never store or log secrets: no tokens, PINs or document contents in the repo, logs or handoff docs.
10. Do not guess. If unsure, mark `UNVERIFIED` or ask the human. Never invent a Windows measurement.
11. This project is fresh: `../rustility-printer` is an abandoned, different design. Do not copy from
    it and do not use it as a reference implementation (`handoff/DECISIONS.md` D-002).
12. Prefer an existing OS feature or a small external tool over unsafe Win32 code. If a step needs
    more than one session, stop and propose a split.

## Before ending a session

Run the "Close Protocol" in WORKFLOW.md.
