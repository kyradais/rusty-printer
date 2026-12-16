# DECISIONS

Short format. Newest first. Decisions are never deleted, only marked `SUPERSEDED by D-xxx`.
The technical reasoning lives in `docs/DECISIONS.md`; this file records the agent-facing decisions.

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
