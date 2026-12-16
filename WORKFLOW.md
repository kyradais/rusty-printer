# WORKFLOW.md

## Work cycle

1. **Take**: pick the top `READY` item in `handoff/BACKLOG.md` (or the one the human names). Set it to
   `IN_PROGRESS`, fill `Owner` (agent/model name) and date.
2. **Understand**: read `handoff/SCOPE.md`, `BLUEPRINT.md` §0 and §4, and the step block of the
   assigned step. If ambiguous, ask the human before writing code.
3. **Implement**: the smallest, cleanest change possible. One item = one verifiable unit of change.
   Only touch the files listed under **Write** in the step block.
4. **Verify**: run the commands under **Verify** in the step block. Record the results as evidence,
   not as claims. On a non-Windows host, additionally run
   `cargo check --workspace --target x86_64-pc-windows-msvc` and mark the step "WAITING FOR MANUAL TEST".
5. **Log**: `handoff/CHANGELOG.md`, `handoff/BACKLOG.md` (status), `handoff/HANDOFF.md`,
   `docs/PROGRESS.md` (tick the step, note deviations), and `docs/DECISIONS.md` if a design decision
   was made.
6. **Hand off**: the item becomes `DONE` (if it meets the DoD) or `BLOCKED` / back to `READY` with a
   note. **Then stop.** Do not start the next step.

## BACKLOG item statuses

`PROPOSED` (suggested, not approved) → `READY` (approved, can be taken) → `IN_PROGRESS` → `DONE`.
Branches: `BLOCKED` (needs input/decision), `DROPPED` (cancelled, reason required).
Only the human (or an explicit user instruction) may promote `PROPOSED` to `READY`.

## Definition of Done

- [ ] Behavior matches the step description in BLUEPRINT.md.
- [ ] The acceptance criterion of the step is met (a Windows criterion needs a real Windows run).
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
      `cargo test --workspace` are green.
- [ ] No changes outside the item's scope; deviations recorded in `docs/PROGRESS.md`.
- [ ] CHANGELOG, BACKLOG, HANDOFF, PROGRESS updated.
- [ ] Important design decisions recorded in `docs/DECISIONS.md` and `handoff/DECISIONS.md`.

## Multi-agent collaboration rules

- **One owner per item.** Do not take an `IN_PROGRESS` item owned by another agent unless its handoff
  is written in `handoff/HANDOFF.md` or the user allows it.
- **Stale lock**: an `IN_PROGRESS` item with no update for over 48 hours is stale. A new agent may take
  it over by writing a note in `handoff/HANDOFF.md`.
- **Do not rewrite a previous agent's work** just because of style. Follow existing conventions. If
  there is a strong reason to change, record it in `docs/DECISIONS.md` and get the user's approval.
- **Docs vs code conflict**: running code is fact. Fix the wrong doc and log it.

## Start Protocol

1. Read in the order defined in `AGENTS.md`.
2. Run `git status` / `git log -5` and compare with `handoff/HANDOFF.md`. If they differ (unrecorded
   changes exist), note the finding under "Anomalies" in HANDOFF.md before continuing.
3. Write in `handoff/HANDOFF.md`: the taking-over agent/model + time.
4. Confirm briefly to the user: "Resuming from <position>, working on <item>."

## Close Protocol

1. Ensure no half-finished work is left without a note.
2. Update `handoff/HANDOFF.md` (all sections), `handoff/CHANGELOG.md`, `handoff/BACKLOG.md` and
   `docs/PROGRESS.md`.
3. Commit using the convention below.
4. Summarize to the user: what's done, what's left, next step. Then stop.

## Commit convention

`<type>(<area>): <summary>`, types: feat, fix, refactor, docs, test, chore. Include the backlog ID,
e.g. `feat(ipp): parse operation group (BL-002)`.

## CI/CD

- Pipeline: `.github/workflows/ci.yml`, on every push and pull request to `main`.
- Jobs: `linux` (ubuntu-latest: fmt, clippy, test, build) and `windows` (windows-latest: build, clippy,
  test).
- Agent may deploy: n/a — no deploy target yet. Installers are a later step (BL-012).
- Environments: none yet.
- Rollback: not applicable (no release artifacts).

## If a session is cut off abruptly

`handoff/HANDOFF.md` is updated after every task, so the next agent only needs HANDOFF.md plus
`git diff` to see uncommitted work.
