# Sub-task nesting on the Board and in the task panel

Status: draft design for issue #150. Mockup: `sub-task-nesting-mockup.html` (dark and light via
`prefers-color-scheme`, width and reduced-motion toggles). No app code changed. Builds on
`workflow-board.md` section 2 (columns, card states, `m` Move menu, FLIP at 200 ms).

## Today

`Task.parent` (a task key such as `local:12` or `github:o/r#12`) already exists; `TaskCard` prints
"sub of #12" as a tiny tag. Cards are flat, each in the column of its own status. Local tasks and GitHub
sub-issues carry the same `parent` field, so one UI serves both.

## Options

| Option | What it is | Verdict |
|---|---|---|
| A. Parent group | A container per parent holding its children as cards | Rejected: children have their own status, so the group must span four columns or force them into one. Breaks the "column = status" model and drag and drop. |
| B. Indented child cards | Children rendered as full cards under the parent in the parent's column | Rejected: a child in progress would sit in Todo. Status becomes ambiguous and the column grows with N children. |
| C. Expandable parent + parent chip (recommended) | Children stay flat cards in their own column. The parent card shows progress and expands to a compact child list. Each child card shows a parent chip. | Keeps columns and drag and drop unchanged; the breakdown is visible without a new layout. |

## Recommended: C

### Parent card (Board)

- Stays in its own status column. Under the title: a segmented progress bar (done / in progress /
  open, using `--green`, `--teal`, `--line`) and the text `2/5 done`. The bar has `role="progressbar"`
  with `aria-valuenow`, `aria-valuemax` and `aria-valuetext="2 of 5 sub-tasks done"`.
- A chevron button `aria-expanded`, label "Show 5 sub-tasks". Collapsed by default; state is kept per
  parent in session storage.
- Expanded: a list of child rows inside the card: status dot, `#n`, title (one-line ellipsis), and the
  status name. Row click opens the child in the task panel. Rows are not draggable (children are dragged
  as their own cards). Over 6 children the list shows 6 rows and a "Show all 14" button; the list
  scrolls inside max-height 240 px beyond that.
- Parent with no children: no bar, no chevron, nothing changes. A parent whose children were not
  loaded shows `0/0` as absent, never as `0/0 done`.

### Child card

- A parent chip above the title: `↳ #12 Export orders` (one line, ellipsis, full text in `title`),
  replacing the "sub of" tag. The chip is a button: it opens the parent in the panel.
- If the parent is not on the Board (archived, other repository), the chip is plain text with the key.
- A child in Done stays muted as today; the parent counts it.

### Task panel

- Parent: a "Sub-tasks" section after the description: header `Sub-tasks 2/5` with the same bar, then one
  row per child (dot, `#n`, title wrapping to two lines, status pill). Enter or click opens the child in
  the panel; the panel header then shows a breadcrumb `Parent title > #n`, and Back (Alt+Left) returns.
- Child: breadcrumb at the top of the panel, plus a "Parent" row linking to the parent with its
  `done/total`. Siblings are listed under it as in the parent's list (current one marked).
- Empty parent: the section is hidden. Many children: first 10, then "Show all 14". Loading: three
  skeleton rows. Error: inline "Sub-tasks unavailable" with Retry; the rest of the panel stays usable.

### Drag and drop

- Flat tasks and children behave exactly as today: dropping on a column runs that column's action
  (#98). Only columns are drop targets; a parent card is never a drop target and shows no drop
  highlight, so nothing can be dropped "into" it. Re-parenting is out of scope.
- Dragging a parent moves the parent only. Children never move with it.
- Dropping a parent on Done while children are open is allowed by the server; the UI then shows the
  existing action notice "3 sub-tasks still open" (text from the API, see below). No cascade.
- Dragging a child out of an expanded list is not offered; the same card is available in its column.

### Motion

Expand and collapse animate height via `grid-template-rows` 0fr to 1fr plus opacity, 180 ms. The progress
bar segments animate `transform: scaleX` when a count changes (200 ms). A child changing column keeps the
FLIP move. Reduced motion: no transitions; the list opens instantly and the changed row gets a 600 ms
highlight (as in `workflow-board.md`).

### Keyboard

Cards are focusable (Enter opens). The chevron and the parent chip are buttons in tab order after the card
main button. `Right` expands and `Left` collapses when the card is focused. In the list, Up and Down move
between rows, Enter opens, Escape returns focus to the chevron. `m` opens "Move to" for a card; nothing is
drag-only. Focus ring: `2px solid var(--teal)`, offset 2.

### Narrow width (375 px)

Columns keep their horizontal snap. The progress text moves under the bar; child rows hide the status
name and keep the dot (also in `aria-label`). The panel is already full width; breadcrumb truncates the
parent title with ellipsis. Targets are at least 40 px high.

### Long titles

Card title clamps to two lines, chip and child rows to one line; the panel rows wrap to two. Full title in
`title` and in the panel header.

## Data the UI needs (Rust computes, React renders)

Per `Task` in the tasks response (additive fields, contract and fixture change per rule 2):

- `parent`: already present (task key). Add `parentTitle?: string` and `parentStatus?` so the chip needs no
  lookup and works when the parent is off-board.
- On a parent: `children: { key, number, title, status }[]` (ordered by number) and
  `childCounts: { total, done, inProgress }`. Rust derives both from `parent` links for local tasks and
  from forge sub-issue links for GitHub, so the two sources share one shape.
- `openChildren: number` or an equivalent warning string in the drop response when a parent is moved to
  Done with open children.
- The panel reads the same `children` and `childCounts`; no client regrouping or counting. If the list is
  capped server-side, return `total` so "Show all N" stays honest.

## Open points

- Whether the parent column should offer "collapse all sub-task lists".
- Cycles or depth above 2: the design supports one level only; deeper links are shown flat with the chip.
