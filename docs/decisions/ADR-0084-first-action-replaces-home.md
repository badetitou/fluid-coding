# ADR-0084: The app opens on the first action; Home is retired

Status: accepted (#366)

## Context

Home (`NowPage`) was a page of blocks (working, needs you, next) reached from the rail. With several agents
running in parallel it made the user come back to a page to learn what waits. The ambient rail (#367) now
shows agent state and the first waiting decision on every page, and `/api/now` serves an ordered `needsYou`
list (#357), so the page has no job left.

## Decision

- Home leaves `stageItems`; `NowPage` and the blocks only it used are deleted. `NowProvider`, `useNow`, the
  polling model and the task composer (used by the dock) stay.
- `/` renders `HomeRedirect`: on the first visit of an app open it replaces itself with the first `needsYou`
  item's target, any later visit goes to `/board`.
- Targets, because no dock event addresses a patch or a task: a **question** opens `/board` with the dock on
  that conversation (existing `conversationHandoff`); a **patch** opens `/review/changes?branch=<branch>`
  (branch looked up in `toReview.patches`; plain `/review/changes` if unknown); a **task in review** opens
  `/board`; an **empty list** opens `/board` with the dock in Create a task (`newTask`); a **failed**
  `/api/now` opens `/board`.
- "Once per app open" is a module flag, reset by a reload. No storage: a new tab or restart is a new open.

## Consequences

- No page summarises the day any more; the rail and the Board do. `docs/design/home-now.md` describes the
  redirect and the rail.
- A patch or task is not selected on arrival (Review shows the branch, the Board shows all cards). A future
  dock or page event can refine the targets without changing the model (`pages/now/firstAction.ts`).
- Old `/` bookmarks still work: they land on the first action, then the Board.
- `needsYou` stays server-ordered; the client never re-sorts.
