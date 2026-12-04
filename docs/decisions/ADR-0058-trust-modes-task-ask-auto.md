# ADR-0058 — Trust modes are `task` · `ask` · `auto`; legacy values are refused

- Status: proposed
- Date: 2026-12-01
- Reset note: ADR-0007, which it amends, is archived; this ADR now sets the trust default.
- Deciders: Benoit (to validate)
- Amends: ADR-0007 (default trust `propose`), ADR-0040 (access table), ADR-0035 (task intake)

## Context

`TrustMode` was `propose` (default) · `edit` · `auto`, mirrored by a separate `ProjectTrust` enum, a
settings `TrustView` enum and three zod enums. `propose` meant "read the repository and return patch
proposals". In practice the read-only runs that matter are the issue-intake conversations (Home
composer, teams assistant), which never want a patch, while real code changes go through a task
worktree (`edit`, `auto`). The names did not say what the user chooses: shape work, change code after
permission, or change code and run the checks.

## Decision

1. One enum, `fluid_core::TrustMode` (`plugins/trust.rs`): `Task` (default) · `Ask` · `Auto`,
   serialized as `task` / `ask` / `auto`. `ProjectTrust` and the settings view are aliases of it;
   zod has one `trustModeSchema` (`packages/contracts/src/trust.ts`) behind `agentTrustModeSchema`,
   `projectTrustSchema`, the edit, Now and setup contracts. `task` is the default everywhere.
2. `ask` keeps the former `edit` behaviour: in a task worktree the agent edits files after the ACP
   permission answer; outside one it may still return patches and request a checkpoint. `auto` is
   unchanged.
3. `task` runs the issue-intake conversation. It is read-only, never creates a worktree, and never
   proposes code: the ACP prompt asks for messages only, the fake agent answers without a patch, and
   patches an agent returns anyway are dropped with a visible message (not silently). Intake, the
   teams assistant and team delegation run at `task`; task start and review comments stay `auto`. An
   edit apply at `task` is refused (`choose ask or auto`).
4. `propose` and `edit` are not mapped. Deserializing them — from `.fluid-coding/project.json`
   (`defaultTrust`, a repo's `trust`), a setup request, a stored chat session or an API body — fails
   with the typed `UnknownTrustMode { value }`, whose message names the value and the accepted values
   (`unknown trust mode \`edit\`; accepted values: task, ask, auto`). zod reports the same message.
5. Exception (#210): when `.fluid-coding/project.json` is loaded, an invalid `defaultTrust` or repo
   `trust` does not stop the app. The loader ignores it with a `tracing` warning naming the file, the
   field and the value, and uses `task` — the most restrictive mode, never a wider inherited default.
   Legacy values are still not mapped to their new equivalents.
6. Exception (#212): when a stored chat session in `.fluid-coding/sessions/` is read, an invalid
   `trust` is ignored the same way (warning naming the file and field, loaded at `task`). One old
   file no longer makes every conversation list, the latest session and the pending-turn check fail
   with `unknown trust mode`. The file is rewritten with `task` the next time the conversation is saved.

## Consequences

- A stored session with a legacy value loads at `task` with a warning (decision 6). An API body with a
  legacy value is still refused. A project file with one loads at
  `task` with a warning (decision 5); the user raises it again by hand. Migration tooling is out of
  scope (#201).
- The browser's saved chat-mode preference is not repository state: an unknown stored value still
  falls back to `auto` there.
- The dock's mode selector shows the new values; its redesign is a separate issue.
