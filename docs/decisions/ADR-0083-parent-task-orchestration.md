# ADR-0083 — A parent task in progress orchestrates its sub-tasks as a stacked chain

- Status: proposed
- Date: 2026-12-11
- Deciders: Benoit
- Builds on: ADR-0029 (Start Work in a task worktree), ADR-0011 (one issue, one branch), ADR-0016 (pull
  request from the Changes decision bar), ADR-0054 (agents through ACP), ADR-0058 (trust modes). The
  sub-task nesting (#150) and the autowork queue (workflow step 4.2) are the existing pieces it reuses.

## Context

Sub-tasks already nest under a parent on the board (`parent` and `children`, `tasks/nesting.rs`). Three things
do not yet serve a parent that is broken into several steps:

- **Moving a parent to In Progress starts an agent on the parent itself.** The start path (`start_run`,
  `routes/task_start.rs`) builds one brief from the parent and runs one agent in one worktree. Its children
  are ignored.
- **Children have no order and no chain.** The autowork queue (`autowork.rs`) picks `autowork` tasks one at
  a time, by number, and never looks at parents. Each child branch starts from the base, so later steps cannot
  build on earlier ones.
- **Every pull request targets the base branch.** `delivery.rs` asks the agent to open its draft request into
  "the base branch", which is `main` in practice. A stack of requests, each targeting the one below, is not
  possible.

The user wants one parent to drive its sub-tasks over time, one agent at a time, and to end with several pull
requests stacked on each other.

## Decision

1. **A parent in progress orchestrates its children.** Moving a parent with children to In Progress starts
   the orchestration, not an agent on the parent. A parent with no children keeps today's behaviour. The parent
   carries an `orchestration` setting in its task file: `off` (default) or `stacked`. The board offers the
   switch on the parent card; a parent with `off` moved to In Progress behaves as today.
2. **The next step is a pure decision in `fluid-core`.** A function takes the parent's children in order and
   their statuses, and returns the next child to start and the branch it must build on, or nothing. Order is the
   child's issue number, with an explicit `order` list in the parent's task file as an override. Child `k` is
   ready when child `k-1` is `InReview` (its request is open) or `Done`. The function has no I/O and is tested
   without a server.
3. **No new state for progress.** Child statuses already say where the chain is (`TaskStatus`, the forge
   request state). The orchestration keeps no second copy in a cache.
4. **The driver is the existing queue.** The autowork tick handles a parent with `orchestration: stacked`: when
   no agent runs, it asks the pure decision for the next child and starts it through `start_run`. That path still
   goes through the Agent port (ACP) and one worktree per child. There is no private loop (AGENTS.md
   non-negotiable 10). One agent slot stays app-wide, so children run one after another.
5. **A child is built on its predecessor.** The child's worktree is created from the predecessor's branch, not
   from the base. The handoff prompt names that base and says to rebase onto it, never onto `main`, when the
   predecessor is still open.
6. **Each child opens a request into its predecessor's branch.** The first child targets the base. The delivery
   instructions name the target branch. When a request in the chain is merged, the next request is retargeted to
   the base (GitHub first; GitLab later, see Consequences).
7. **Stacking is per parent, not global.** Only a parent set to `stacked` changes base branches. A plain task
   keeps targeting the base, so existing flows do not change.
8. **Forge contract.** `NewReview` gains an optional `base`; the GitHub forge fills it, and a retarget operation
   is added to `ForgePort`. Process forges keep refusing it (`ForgeOperation` reports it as unsupported).

## Consequences

Positive:

- One parent in progress produces a chain of requests without the user starting each step.
- The chain uses only existing pieces: task status, the queue, `start_run`, the Agent port and the forge.
- The decision function is pure and tested at the lowest layer.

Negative:

- Sequential runs are slow for long chains. Parallel runs of independent children are out of scope here.
- A failed or abandoned child stops the chain at that step. The chain waits for the user; it does not skip.
- GitLab has no native sub-issues (STATUS.md), and its request retargeting is not in this ADR. Stacking starts
  on GitHub. A GitLab parent keeps `orchestration: off`.
- A child's worktree depends on its predecessor's branch. Re-running the predecessor after the child has started
  leaves the child behind; the user rebases by hand (no automatic cascade).

## Alternatives considered

- **Run every child at once in separate worktrees, all targeting the base.** Rejected: the requests do not
  build on each other, and the one-agent-slot rule of the queue would be broken.
- **Ask an agent to plan and drive the parent.** Rejected: the orchestrator would be a second tool loop around
  the agent. The chain is deterministic, so a pure function and the existing queue do the job.
- **Wait for each request to merge before starting the next child.** Rejected as the default: it serialises
  review and build. Stacking lets the next step start while the reviewer reads the one below. The merge
  wait may become an option later.
- **Keep the parent start as it is and add a separate "Orchestrate" button.** Rejected: the board would expose
  two overlapping starts, and moving a parent to In Progress would still do the wrong thing.

## Implementation slices

Each slice is one issue and one minimal pull request. The parent tracking issue lists them.

1. Pure orchestration decision in `fluid-core` (next child, base branch), with tests.
2. Task worktree from a given base branch, and the handoff prompt that names the base.
3. The `orchestration` setting on a parent (task file, contract, board switch) and the autowork driver.
4. GitHub request base: `NewReview.base`, retarget on merge of the request below.
5. Board progress for the chain on the parent card, using the existing child counts.
