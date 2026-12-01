# ADR-0056 — Review starts on the task; the branch menu is a second path

- Status: accepted
- Date: 2026-12-01
- Deciders: Benoit (to validate)
- Amends: ADR-0043 (where the review scope is set and shown)

## Context

ADR-0043 made the review target one server-side switch, set from a topbar selector. Review had eight
entry points and four verbs, and the selector looked like a branch label: nobody learned that it changes
what every page shows. Home links appended `?patch=` and `?worktree=` that no page read.

## Decision

- **Set on the task.** One verb, **Review**, on the Board card, the task detail, the Home "Review queue"
  and "Current task" cards, and the Home patch rows. Each opens `/review/changes?task=<key>` (the current
  task card uses `?worktree=`). Dropping a card on the Review column does the same.
- **One link mechanism.** The Review page reads `?task=`, `?branch=` or `?worktree=`, resolves it against
  `GET /api/review` options (task key, branch name or worktree path), sets the target with
  `POST /api/review`, reloads the workspace, then removes the parameter from the URL (replace), so a refresh
  does not re-apply it. A request that matches nothing shows a message in the bar and changes nothing.
  `?patch=` is gone: a patch has no review target of its own; its row links to its task.
- **Shown on the page.** The Review page starts with a bar: "Reviewing #14 Title" (or "Reviewing branch X",
  or "Reviewing the main checkout") and **Back**. Back returns the views to the main checkout and goes to
  the previous page (the Board when the page was opened directly). The tabs replace history entries, so
  one Back leaves Review.
- **Topbar.** The selector becomes the menu **Review a branch** (same list, same delete). Picking an entry
  sets the target and opens Review. While a target is set the trigger reads "Reviewing <branch>" on
  every page, so the scope stays visible outside Review too.
- **Still global server state.** The target stays in server memory (ADR-0043): the workspace snapshot
  that every page reads is one object, so a per-tab or per-URL scope would need per-request snapshots.
  The URL carries a request to set it, not the scope. Old routes keep redirecting with their query string.

## Consequences

- Two tabs share one scope; the last Review wins. The bar and the topbar show it, which is the mitigation.
- Forge tasks and tasks without a worktree have no review target; their Review link lands on the bar's
  "Nothing to review" message.
- The target is cleared only by choosing the main checkout, Back, or switching project
  (`workspace::replace`). Merging or dropping a task does not clear it, so a scope left on a merged
  task stays visible in the bar and the topbar until the user presses Back.
- A "nothing to review" message belongs to the scope it was raised under; it clears when the scope
  changes or on Back.
- Merge and the review comment stay where they are; the decision bar is a separate decision.
