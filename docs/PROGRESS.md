# PROGRESS

Checklist of the BLUEPRINT step roadmap (§6). One STEP per session; tick a step only when its
acceptance criterion is met **on a real Windows machine** where the criterion demands it.

Legend: `[ ]` not started · `[~]` in progress · `[x]` done · `[!]` waiting for manual test

## Milestone M0 — Foundation & proof (GATE)

- [x] **S00** — Workspace scaffold. `cargo build --workspace` green, CI configured.
- [ ] **S01** — `rusty-ipp`: minimal IPP codec (RFC 8010), golden bytes.
- [ ] **S02** — Loopback spike (GATE). Nothing else starts before this passes.
  - [ ] Spike IPP listener on `127.0.0.1:47633`
  - [ ] PowerShell install-method scripts (§5.6)
  - [ ] `docs/SPIKE-RESULTS.md` answers the 6 questions
  - [ ] Human run on Windows 10 → document arrives intact in `spool/`
  - [ ] Human run on Windows 11 → document arrives intact in `spool/`

## Milestone M1 — The server can print

- [ ] **S03** — PrintBackend, printer list, SumatraPDF printing.

## Milestone M2 — Pair and print end-to-end (no GUI)

- [ ] **S04** — Server core: config, DB, TLS, pairing.
- [ ] **S05** — Server job intake, queue, workers.
- [ ] **S06** — Client core (CLI): discover, pair, upload.
- [ ] **S07** — Client service: loopback IPP + printer install.

## Milestone M3 — Queue visibility

- [ ] **S08** — Events, queue position, notifications, cancel.

## Milestone M4 — User interfaces

- [ ] **S09** — Server tray + admin web UI.
- [ ] **S10** — Client tray UI.

## Milestone M5 — Packaging & hardening

- [ ] **S11** — Installers & autostart.
- [ ] **S12** — End-to-end test matrix & docs.

## Deviations

(None yet.)

## Open issues

- **D1 language** undecided in BLUEPRINT §4: Rust (default) vs C#/.NET 8. The workspace is Rust; ask the human before S03.
- **D2 license** suggested Apache-2.0; confirm with the human (SumatraPDF is GPLv3, invoked separately).
- **D3 ports** 47631 TCP (API), 47632 UDP (discovery), 47633 TCP (client loopback IPP). Never port 631. Confirm with the human.
- **D4** server also as a Windows Service (default: tray app with autostart first). Confirm with the human.
