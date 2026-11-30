# ADR-0050 — Board CI icons read one grouped route

- Status: accepted, implemented on branch `122-ic-ne-d-tat-ci-sur-les-cartes-github-du`; not yet merged
- Date: 2026-11-30
- Deciders: Benoit (to validate)
- Relates to: #95 (linked requests in the task panel)

## Context

The task panel already reads a GitHub task's linked pull requests and their aggregated checks through
`GET /api/tasks/{key}/pull-requests`. Calling that route from every board card would issue one
forge read per card, and a client-side cache would duplicate the server's forge knowledge. The board
also has no polling: it reloads on the refresh button and after card actions.

## Decision

1. **`GET /api/tasks/checks?keys=...` returns `{ checks: { [taskKey]: state } }`.** The server lists
   the GitHub repository once, reads each head commit's checks once, and folds the states of all
   requests linked to a task in pure `fluid-core` (`merge_check_states`). A key is absent when no
   request is linked; that is distinct from `none` (a request with no checks). A failed forge read
   fails the whole batch instead of returning an empty success.
2. **`useTaskChecks(keys, refreshToken)` owns the single read.** `TasksPage` passes the visible
   GitHub keys and a revision bumped by the board's refresh, drop, merge and start flows. The hook
   has no timer and never runs inside `TaskCard`; cards receive their state as a prop. An error is a
   visible alert and an empty icon map, never a green icon.
3. **The icon is a pure function of that state.** `taskChecks/model.ts` maps success/failure/pending
   to a labelled check/cross/blue spinner and maps `none` and no key to no icon. `TaskChecksIcon`
   only renders the result; reduced-motion users get no rotation. Shared fixtures cover all five
   states on both the Rust and zod sides.

## Consequences

- One board refresh costs one browser request; the number of forge calls no longer grows with the
  number of cards sharing a repository or a head commit.
- The detail panel keeps its own route: it needs the requests, not just their aggregate.
- The board icon is deliberately shallow: no check detail, no click and no polling while a run is in
  progress. A pending icon is a snapshot refreshed by the next board action or refresh.
- Adding a new aggregated state requires updating the Rust enum, the zod enum, the shared fixture and
  the pure mapping together.
