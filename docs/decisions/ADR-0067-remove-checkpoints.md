# ADR-0067 — Checkpoint restore is removed

- Status: accepted
- Date: 2026-12-08
- Deciders: Benoit
- Supersedes: the checkpoint clauses of [ADR-0013](./ADR-0013-plugin-delivery-tiers.md),
  [ADR-0014](./ADR-0014-projects-and-multi-repo-workspaces.md),
  [ADR-0029](./ADR-0029-start-work-task-worktree.md) and
  [ADR-0058](./ADR-0058-trust-modes-task-ask-auto.md). The archived [ADR-0007](./archive/ADR-0007-change-brief-trust.md)
  and [ADR-0012](./archive/ADR-0012-poc-scope.md) stay history, not rules.

## Context

The agent dock's Changes panel was the only surface that listed and restored checkpoints. That panel is
gone: Home applies a proposed patch, and the Changes page reviews the resulting diff. The checkpoint store
was in-memory, so a restart lost it anyway, and nothing read the prior file contents it kept.

The store still allocated a checkpoint on every apply, kept worktree roots for restores, and carried
`checkpointId` in the apply response and `baseCheckpoint` on proposals. The ACP prompt and the agent answer
contract still advertised a `checkpoint` flag whose only effect was an advisory message.

## Decision

Remove the checkpoint feature end to end:

- `CheckpointStore`, `Checkpoint`, the `checkpointId` and `baseCheckpoint` wire fields;
- `GET /api/checkpoints` and `POST /api/checkpoints/{id}/restore`;
- the agent-facing `checkpoint` flag, its prompt text and its advisory message;
- the checkpoint schemas in `packages/contracts` and their mocks and tests.

Apply stays deliberate: every file patch is validated against its declared repo before the first write, and
each write uses a temp sibling plus rename. `AppState.applied_patches` still removes an applied proposal
from the Home review list.

## Consequences

- The app has no undo for an applied patch. A partially failed multi-file apply can leave earlier files
  written, exactly as it could before when no UI could reach the restore route.
- The task worktree, its branch and git itself are the recovery path.
- Proposals remain in memory until persistence lands; applying one is still explicit.
- A future undo feature needs a new ADR. It should not revive this store: it must define persistence,
  repo scope and a UI entry point together.

## Out of scope

- Persisting proposals.
- A branch-level or worktree-level undo.
- Changing what trust modes allow; only the checkpoint side effect is removed.
