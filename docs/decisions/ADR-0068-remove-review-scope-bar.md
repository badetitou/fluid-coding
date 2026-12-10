# ADR-0068 — The Review page has no scope bar

- Status: accepted
- Date: 2026-12-10
- Deciders: Benoit
- Supersedes: the "Shown on the page" clause and the bar-note consequence of
  [ADR-0056](./ADR-0056-review-starts-on-the-task.md)

## Context

ADR-0056 put a bar at the top of Review: "Reviewing #14 Title", "Reviewing branch X" or "Reviewing the
main checkout", with Back, plus notes for a missing target or a read error. In practice the bar repeated
what the page already says: the review content is the active scope, and the topbar selector still names
it outside Review. It also took vertical space above every tab, duplicated the "Review a branch" entry
point, and kept label, Back and notice state in the page that only the bar read.

## Decision

Remove the Review page bar and the logic that only served it:

- `ReviewScopeBar`, its tests and the `.review-bar` styles;
- `scopeBar` and its label model in `layout/reviewScope.ts`;
- the bar-only `title`, `error` and `missing` state in `useReviewScope`. A link that resolves to nothing
  keeps the current scope and leaves a console warning instead of a page note.

The rest of ADR-0056 stays: `?task=`, `?branch=` and `?worktree=` still set the server-side scope, then
leave the URL; the topbar "Review a branch" menu still sets and shows it. Leaving through Merge or
Discard still returns the views to the main checkout and to where the review started.

## Consequences

- Review starts directly with its tabs; the content and the topbar selector show the scope.
- A link to a task without a worktree, or to an unknown branch, no longer explains itself on the page.
- The page has no Back button. The topbar selector remains the way to return to the main checkout.
