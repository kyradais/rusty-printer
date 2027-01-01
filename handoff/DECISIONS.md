# DECISIONS

Short format. Newest first. Decisions are never deleted, only marked `SUPERSEDED by D-xxx`.
The technical reasoning lives in `docs/DECISIONS.md`; this file records the agent-facing decisions.

## D-013 Pump the native Windows tray window messages
- Date: 2026-12-30 | By: Copilot SDK | Status: ACTIVE
- Decision: run the Windows message pump on the tray-icon creation thread and attach an initial menu before the icon is shown. `rusty-tray` directly depends on the already-locked `windows-sys` API for this; no GUI framework is added.
- Impact: BL-018/S10c fixes the shared tray event loop for both Server and Client. Manual Windows 10/11 menu/action tests remain required.

## D-014 Run the server backend as a Windows Service
- Date: 2026-12-30 | By: human + Copilot SDK | Status: ACTIVE
- Decision: the Server's API, queue, and print workers run as an automatic Windows Service so printing is available before login. The dashboard and tray remain interactive user-session processes and are separated from the service. The Client keeps its existing automatic Windows Service. Tray icons appear only after a user logs in.
- Impact: BL-017/S11b separates Server service and tray lifetimes; S11c adds Settings controls for service-at-boot and tray-at-login startup. The service's access to installed printers must be verified on Windows; no pre-login tray icon is promised.

## D-015 Persist dashboard theme per browser origin
- Date: 2027-01-01 | By: human + Copilot SDK | Status: ACTIVE
- Decision: provide an accessible light/dark switch on both dashboards and persist each choice in browser `localStorage` for that origin. Keep the existing dark appearance as the default and when stored data is missing or invalid.
- Impact: BL-019 changes only dashboard presentation; no server/client config, database, or API setting is added. Storage errors must be visible and must not prevent use of the dashboard.

## D-012 Client-managed print Properties
- Date: 2026-12-29 | By: human + Copilot SDK | Status: ACTIVE
- Decision: save managed options as defaults per installed client profile; open an in-app editor from the profile in the tray and the installed-printer card; retain Windows printer Properties as a separate fallback. Support only backend options verified by the server; expose odd/even page selection and leave quality unavailable under the current SumatraPDF CLI backend.
- Impact: BL-016/S10b implements the options path for both the dashboard watcher and Windows Service.

## D-011 Separate GUI launchers; keep the CLI binaries
- Date: 2026-12-29 | By: human + Copilot SDK | Status: ACTIVE
- Decision: add console-free Windows GUI launchers for the server and client desktop experiences and include each launcher with its matching binary in the portable ZIP. Preserve the existing console CLI binaries; keep the client Windows Service separate.
- Impact: BL-015/S11a builds the launchers and updates the ZIP builder. S11 installer/autostart will use them for desktop startup.

## D-004 The client intake path is Plan C: the local file drop (ACTIVE)
- Date: 2026-12-16 | By: human + agent | Status: **ACTIVE** — signed off by the human on 2026-12-16
- Context: S02 is stuck. The IPP Class Driver can only send a job through the IPP port monitor
  (`ippmon.dll`), which was missing on the machine of run 6, so the job was thrown away silently.
  Plan C (Microsoft Print To PDF on a file port) needs no optional Windows feature.
- Decision: none yet. The full reasoning, the answers to the three questions of the human, the way
  the print options travel and the must-fix list M1–M9 live in `docs/DECISIONS.md` D-007.
- The print options travel separately from the PDF in the `X-Options` header (BLUEPRINT §5.1) and
  the server turns them into the SumatraPDF command (§5.4). **The server is the supervisor**: it
  overrides what the real printer cannot do and returns what it really used in `X-Applied-Options`.
- Impact: **do not change BLUEPRINT.md until the human signs it off.** Keep BL-003 running.

## D-002 Fresh project, no reuse of rustility-printer
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: the earlier `rustility-printer` (IPP/IPPS bridge for driverless clients) is abandoned and is a different design.
- Decision: `rusty-printer` starts from an empty repo. Only BLUEPRINT.md is carried over.
- Rejected alternatives: copying the old IPP codec or spike harness — different crate set and architecture.
- Impact: `../rustility-printer` is out of scope. Do not read it as a reference implementation.

## D-001 BLUEPRINT.md is the technical source of truth
- Date: 2026-12-16 | By: human | Status: ACTIVE
- Context: the human supplied BLUEPRINT.md as the specification.
- Decision: architecture, conventions and the step roadmap follow BLUEPRINT.md exactly. `handoff/` files record process and state; on a technical conflict BLUEPRINT.md wins and the other doc is corrected.
- Impact: an agent that changes the design records it in `docs/DECISIONS.md` first.

## D-003 Handoff structure is mandatory
- Date: 2026-12-16 | By: agent | Status: ACTIVE
- Context: the project is built one STEP per session, by different agents over time.
- Decision: every session ends with an updated HANDOFF.md, CHANGELOG.md and BACKLOG.md, and exactly one step is taken per session.
- Impact: a new agent starts from AGENTS.md → handoff/HANDOFF.md and needs no conversation history.
