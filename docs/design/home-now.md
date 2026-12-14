# Opening the app: the first action and the ambient rail

Status: implemented (#366, ADR-0084). This replaces the old Home ("Now") page spec; the page and its
blocks are gone. `GET /api/now` is still the one aggregate behind it, computed in Rust.

## Purpose

The user runs several agents in parallel and wants less context switching. Two pieces answer
"what needs me?" without a page of its own:

1. **The ambient rail** (bottom status bar, `layout/AmbientRail*`): how many agents run, how many
   decisions wait, and the first waiting item with one action. Visible on every page.
2. **The first-action redirect** (`pages/HomeRedirect.tsx`, `pages/now/firstAction.ts`): opening the app
   lands on the first thing to do instead of a summary page.

Both read the same polled state: `NowProvider` / `useNow` (`pages/now/useNowSource.ts`), mounted once in
the shell. The client never sorts or joins: the server orders `needsYou` (most sessions unblocked first,
then oldest) and the client takes the first item.

## Data used

| Field of `/api/now` | Used for |
|---|---|
| `fleet` | rail: running agents |
| `needsYou` (`question`, `patch`, `taskInReview`) | rail: waiting count and first item; redirect target |
| `toReview.patches` | redirect: finds a patch's branch from its id |
| `errors`, request failure | rail: error state with Retry; redirect: Board fallback |

`currentAgent`, `currentTask`, `nextTask`, `reviewQueue` and `warnings` stay on the wire for other readers
(the dock reads `currentAgent`); no page renders them.

## The redirect

`/` has no page. Its route renders `HomeRedirect`, which waits for the first `/api/now` answer (an
sr-only "Finding what to do first…" status meanwhile, no spinner flash) and then replaces the history entry:

| First `needsYou` item | Goes to | Also |
|---|---|---|
| `question` | `/board` | opens the dock on that conversation (`conversationHandoff`) |
| `patch` | `/review/changes?branch=<branch of the patch>`, or `/review/changes` if the branch is unknown | none |
| `taskInReview` | `/board` | none |
| none (list empty) | `/board` | opens the dock in Create a task (`newTask`): the next-task intake |
| `/api/now` failed | `/board` | none |

Rules that keep it from trapping the user:

- **Once per app open.** A module flag (`firstActionPending`) is set after the first redirect; a reload
  (new app open, or the post-setup `window.location.assign('/')`) resets it. Later visits to `/`, such as
  an unknown path (`*` redirects to `/board`), go straight to `/board`.
- **No history entry.** `<Navigate replace>`, so Back leaves the app's previous page, never `/`.
- **No endless wait.** A failed answer falls back to the Board at once; an answer that has not come after 4 s (`FIRST_ACTION_TIMEOUT_MS`) does too. Unknown paths go to `/board`, not `/`.

## Navigation

The stage rail is Board, Review, AI review (Settings and More apart). There is no Home item and no link
to `/`; the brand and project switcher do not link to it either.

## States

| State | Behaviour |
|---|---|
| Loading | Blank content with an sr-only status; the rail shows its reserved loading state |
| Failed | Board; the rail shows the error with Retry |
| Empty list | Board with the intake open |
| Narrow width | Unchanged: the dock opens as a sheet (`dockSheet.ts`) |
