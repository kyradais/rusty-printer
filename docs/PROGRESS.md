# PROGRESS

Checklist of the BLUEPRINT step roadmap (§6). One STEP per session; tick a step only when its
acceptance criterion is met **on a real Windows machine** where the criterion demands it.

Legend: `[ ]` not started · `[~]` in progress · `[x]` done · `[!]` waiting for manual test

## Milestone M0 — Foundation & proof (GATE)

- [x] **S00** — Workspace scaffold. `cargo build --workspace` green, CI configured.
- [x] **S01** — `rusty-ipp`: minimal IPP codec (RFC 8010), golden bytes. 33 tests green.
- [~] **S02** — Loopback spike (GATE). Nothing else starts before this passes.
  - [x] Spike IPP listener on `127.0.0.1:47633` (`crates/rusty-client/src/bin/spike.rs`, 8 integration tests)
  - [x] PowerShell install-method scripts (§5.6) — 6 scripts in `tools/spike/`
  - [~] `docs/SPIKE-RESULTS.md` — the 6 questions are laid out, the answers wait for the human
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

- **S01** — `proptest` was added as a dev-dependency of `rusty-ipp`. It is the fuzz tool
  that BLUEPRINT S01 asks for ("a short proptest/fuzz run"), and the alternative was a
  hand-written random-byte generator with a much weaker guarantee.
- **S01** — the `[workspace.dependencies]` block was removed again. No crate uses a path
  dependency yet, and Cargo warns about every unused entry. It comes back in S04, when
  `rusty-server` starts to use `rusty-proto`.

## Deviations (continued)

- **S02** — the spike speaks IPP **2.0** on top of 1.1. Windows sends 2.0 first and falls
  back to 1.1, so both have to work. The wire format of 2.0 is the same as 1.1, so this is
  a version check and not a second parser.

## Open issues

- **S02** — the answer of the spike **is** accepted by Windows now (run 4: five requests
  from Windows, no retry) and **the printer is installed** (run 5, method 2). What is still
  missing is a print job from the Windows spooler: in run 5 the runner skipped every method
  because `Get-PrinterPort` leaves `PortNumber` and `PrinterHostAddress` empty in PowerShell
  5.1, so no print was ever attempted. The details of the port are read from the registry
  now. The package for run 7 is `~/azalea-projects/s02-spike.zip`.
- **S02** — run 6 proved that the `Microsoft IPP Class Driver` can only send a job through
  the **IPP port monitor** (`ippmon.dll`). On the machine of run 6 that file was missing
  while the feature said it was enabled, so the printer in the list was a printer that
  could never print, and the job was thrown away without a word. Run 7 repairs the printing
  stack first (`repair-printing-components.ps1`, called by `run-spike.cmd` itself) and puts
  the printer on an Internet Port, whose name is the url of the printer.
- **S02** — **the intake path of the client is an open decision.** Plan A (the loopback IPP
  endpoint of §5.5) needs the optional Windows feature *Internet Printing Client*
  (`ippmon.dll`), and that file was missing on the machine of run 6 while the feature
  reported itself as enabled. Plan C of §5.7 (`Microsoft Print To PDF` on a file port) needs
  no optional feature and is the leading candidate. The human has to sign it off; the
  reasoning, the answers to the three questions they raised and the must-fix list **M1–M6**
  are in `docs/DECISIONS.md` **D-007** (status PROPOSED). **BLUEPRINT.md is unchanged until
  then.** The Plan C spike itself is `handoff/BACKLOG.md` **BL-014** (status PROPOSED).

(the BLUEPRINT open decisions D1–D4 were answered by the human on 2026-12-16 and are recorded
in `docs/DECISIONS.md` D-001, D-003, D-004 and D-005.)
