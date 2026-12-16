# CHANGELOG

Newest first. One entry per meaningful change.

## 2026-12-16 Hermes Agent
- [BL-001] docs: recorded the human's answers to the BLUEPRINT open decisions.
  - D1 Rust (ACTIVE), D2 Apache-2.0 (ACTIVE) + full `LICENSE` text, D3 ports 47631/47632/47633
    (ACTIVE), D4 the server is a tray app with autostart in v1 (ACTIVE).
  - Updated `docs/DECISIONS.md`, `docs/PROGRESS.md` (Open issues → none), `AGENTS.md`,
    `handoff/HANDOFF.md`.
  - The repo stays local; the human did not ask for a GitHub push.

## 2026-12-16 Hermes Agent
- [BL-001] chore: project made handoff-ready and the S00 scaffold written.
  - Created the workspace: root `Cargo.toml` (members `rusty-proto`, `rusty-ipp`, `rusty-server`, `rusty-client`), `rust-toolchain.toml`, `.gitignore`, `.github/workflows/ci.yml`.
  - Created four crates with stub sources (`rusty-proto` holds the default port constants; `rusty-ipp`/`rusty-server`/`rusty-client` are placeholders).
  - Created `docs/PROGRESS.md` (S00–S12 checklist, Deviations, Open issues), `docs/DECISIONS.md`, `README.md`, and the handoff set (`SCOPE.md`, `BACKLOG.md`, `DECISIONS.md`, `HANDOFF.md`, `CHANGELOG.md`).
  - Copied `BLUEPRINT.md` verbatim as the technical specification.
  - Verification: `cargo build --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` — all green.
  - Notes: no code from the abandoned `rustility-printer` was copied (see handoff/DECISIONS.md D-002). BLUEPRINT open decisions D1–D4 are still unconfirmed by the human.
