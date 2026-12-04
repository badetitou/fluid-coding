# UI readability and dockable spaces — audit and proposal

> **Historical.** An audit of the pre-reset shell. The Tags, Teams and Code pages it names were removed by
> the reset (ADR-0063); the rail is now Home, Board, Review, Plugins and Settings.

Status: proposal. Source: a designer audit and an adversarial review of the shell, on 2026-11-30, at 320, 375,
768, 812×375, 901, 1024, 1280, 1440 and 1920 px, on local demo data (API down). Nothing here is implemented yet.

The owner's complaint: the UI is hard to read, it feels "recent and old at the same time", and the dockable
spaces cannot be arranged the way one wants. It shows more than comparable tools; that stays — the goal is to
make the density legible, not to remove it.

## 1. Why it is hard to read

Ranked by impact. Numbers are counts in `apps/web/src/styles.css` (1324 lines).

1. **Small text with no type scale.** 171 `font-size` declarations: 52× 12px, 38× 11px, 29× 10px, 6× 9px,
   1× 8px, plus one-offs (13.5, 15, 17, 21, 26). Every route has text under 12px in primary paths: the dock
   footer and tab counts (9px), task card actions, column counts, diff numbers, brief labels
   (10px), nav badges (8px), mobile nav labels (9px). Only the page `h1` carries weight; everything else is
   11–14px, so nothing leads the eye.
2. **Monospace is the default voice.** `var(--mono)` is used 116 times, for chrome that is not code: pills,
   filters, panel subtitles, table headers, status bar, composer chips, Settings tabs. 22 selectors add
   uppercase and letter-spacing. Labels look like code, code looks like labels. This is the main "old"
   signal (terminal skin), and it clashes with the rounded, glowing SaaS surfaces — the "recent" signal.
3. **Tokens exist but are bypassed.** 18 distinct `border-radius` values (6px ×32, 8px ×21, 7px ×17, `--r`
   only ×8). Hard-coded colours (`#4b3a7a` ×6, `#6d3037`, `#1b6f69`, `#c33`, `#041c1b` which duplicates
   `--on-accent`, body `#14263a`). Light and solarized themes drift further with each page.
4. **Competing accents and second visual layer.** Teal is primary, link, active, border and send; violet is
   tags, agent, "propose", "default", diff hunks; amber/red/green for status; gradients on `.panel`,
   `.btn-primary`, the dock tab underline (teal→violet) and a radial glow on `body`.
5. **Boxes in boxes.** Hierarchy is carried by 1px borders and ~10px radii at every level (panel → table →
   pill → code block; composer → inset input → chips). Whitespace and type size do almost no work.
6. **Mixed icon vocabulary.** The rail uses SVG (`NavMark.tsx`); elsewhere text glyphs stand in for icons
   (`×`, `＋`, `↵`, `→`, `›`, `⌃`, `✦`, `◇`), at system-font weights and baselines. `.task-advance` ("→") has
   a title but no `aria-label`.
7. **Copy.** "Supprimer" and "Archivées" next to "Trash", "Refresh", "New task". `text-transform:
   capitalize` on `.filter-btn` renders "Github", "Gitlab".
8. **Contrast** (WCAG ratio from token values). fluid-dark passes, but its `--ink-3` (~4.4:1) carries most
   9–11px text. Failures: badetitou-light teal 3.52, amber 2.06, green 2.18, red 3.60, on-accent/teal 3.68;
   solarized-light `--ink-3` 2.93/2.58, teal 3.41, amber 2.98, green 2.97; solarized-dark `--ink-3` 4.11,
   violet 2.97, red 2.81; badetitou-dark violet 2.98; high-contrast amber 3.84.
9. **Pages without a primary focus.** Now repeats the title, numbers its cards "1 / 2" and gives "Current
   agent" a heavy accent border. Tasks: an empty "Select a card to see its brief" panel takes the width and
   clips the "In Review" column at 1440 px with the dock open. Code, Changes, Structure: 3–4 equal bordered
   panels.

## 2. Why the dockable spaces are hard to arrange

What exists: one right-hand agent dock, resizable (drag, arrows, Shift, Home, double-click reset, width in
`localStorage`), a rail that can be left or right (Settings only), and on ≤900 px a bottom sheet with two
heights. Nothing else resizes, collapses or moves.

Bugs reproduced:

- **Blocker — the dock can crush the page.** `dockWidthLimit` is `viewport − 36`
  (`components/agent/dockWidth.ts:9`) and nothing is reserved for the page. Drag to the left edge at 1280 px:
  dock 1244 px, `#main` 60 px, persisted across reloads. Store 900 px then shrink the window to 950: main is
  40 px and the dock overflows the viewport, its close button off-screen. There is no window-resize re-clamp
  in `useDockWidth`. The spec in `workflow-board.md` §1 says 320–720 px; the code drifted from it.
- **No middle layout between 901 and ~1100 px.** At 901 px the default dock (410) leaves 455 px; long
  names truncate with no tooltip.
- **Focus and Escape.** Closing the dock sends focus to `body`; Escape does nothing (`layout/Shell.tsx:36`).
- **Mobile sheet squashes.** Fixed `44dvh`: at 320×568 the page keeps 149 px; at 812×375 landscape the full
  sheet leaves ~0–30 px for messages, peek leaves 128 px for the page. No drag handle. Touch targets stay
  28 px between 721 and 900 px because the 44 px rules only apply at ≤720.
- **Two breakpoints that disagree.** Rail → bottom nav at 720 px (`styles/mobile.css`), dock → sheet at
  900 px (`layout/dockSheet.ts`). From 721 to 900 px the user gets a side rail and a bottom sheet.
- **Keyboard resize is inverted.** ArrowLeft shrinks the dock while dragging left grows it
  (`DockResizer.tsx:61`).

Gaps a user reasonably expects:

- Move the dock left or to the bottom; collapse it to a strip instead of closing it.
- Keep its state: the dock is unmounted on close (`Shell.tsx:42`), so tab, scroll and draft are lost, and
  open/closed is not persisted (reset from viewport width on every load).
- A shortcut to toggle/focus it; maximise on desktop.
- A layout that adapts to the page: the Board needs width, the chat does not always.
- Rail position flickers (defaults to left until the settings request returns).

## 3. Direction

Calm, flat, sans-first. One type scale, one radius scale, one spacing scale. Teal is the only accent;
violet means "agent" and nothing else. Mono only for code, paths, branches, ids and diffs. Regions are
separated by space and one surface step, never a bordered panel inside a bordered panel. One SVG icon set.
The shell gets a small layout model — dock side, size, collapsed, open, tab — that is pure, tested,
persisted per machine, and that always reserves room for the page. Mobile uses the same model with one mode.

## 4. Proposal

### 4.1 Tokens, type, colour (`apps/web/src/themes/`)

- **Type scale:** `--fs-xs 11px` (badges only), `--fs-sm 12px` (floor for readable text), `--fs-md 13px`
  (body), `--fs-lg 15px`, `--fs-xl 18px`, `--fs-h1 clamp(22px, 2.2vw, 28px)`. Line-heights paired.
- **Fonts:** `--font-ui` (sans) and `--font-code` (mono). Chrome moves to `--font-ui`; uppercase +
  letter-spacing kept for table headers only, at 12px `--ink-2`.
- **Radius / space:** `--r-sm 6`, `--r-md 10`, `--r-lg 14`, `--r-pill 999`; `--sp-1…6` = 4/8/12/16/24/32.
- **Colour:** replace the hard-coded hexes with tokens (`color-mix` on `--teal`/`--violet`/`--red`,
  `--on-accent`). Drop gradients except the brand mark and the body glow. Fix every failing pair in §1.8 per
  theme, starting with `--ink-3` and status colours on light themes.
- **Guard test** (`themes/theme.test.ts`): fails on a new hex, an off-scale `font-size`, an off-scale radius
  in `styles.css`, and on any text token under 4.5:1 against `--bg`/`--panel` in any theme.

### 4.2 Icons and copy

- `components/Icon.tsx`: inline SVG, ~20 paths (close, plus, send, chevron, arrow, sparkle, panel-left,
  panel-right, panel-bottom, collapse, grip, more), built on the same approach as `NavMark.tsx`. No new
  dependency. `aria-hidden` on the SVG; the button keeps its `aria-label` (add one to `.task-advance`).
- Translate "Supprimer"/"Archivées"; remove `capitalize` and write "GitHub", "GitLab".

### 4.3 Shell layout model (desktop)

Pure model in `layout/dockLayout.ts` with tests, replacing `dockSheet.ts` and absorbing `dockWidth.ts`:

```ts
type DockSide = 'right' | 'left' | 'bottom';
interface DockLayout { open: boolean; collapsed: boolean; side: DockSide; size: number; tab: DockTab }
const PAGE_MIN = 560;           // px always left to the page
function resolveLayout(saved: DockLayout, viewport: Size): ResolvedLayout; // mode: 'push' | 'overlay' | 'sheet'
```

Rules:

1. The dock never takes more than `viewport − rail − PAGE_MIN` (fixes the blocker). Re-clamped on window
   resize; `aria-valuemax` follows.
2. **Push** when the page keeps ≥ `PAGE_MIN` with the dock at its size; otherwise **overlay**: the dock
   floats over the page edge with a shadow and closes on Escape or outside click. This gives the 901–1100 px
   range a usable page instead of 455 px.
3. **Side:** right (default), left, or bottom (height instead of width, horizontal resizer — `DockResizer`
   gets an `orientation` prop). Chosen from a small menu in the dock header.
4. **Collapsed:** a 40 px strip with the agent mark, status dot and unread count; click or shortcut expands.
   Close stays for "I don't want it".
5. **Kept mounted:** closed/collapsed use `inert` + transform, so tab, scroll and draft survive.
   Transform/opacity 200 ms, none under `prefers-reduced-motion`.
6. **Persisted** in `localStorage` (`fluid:dock-layout`), same mechanism as today's width; rail position
   cached there too, then synced with settings (no flicker).
7. **Keyboard:** Cmd/Ctrl+J toggles and focuses the composer; Escape in overlay/sheet closes and returns
   focus to the top-bar toggle; arrow keys move the divider in the direction pressed.

Components: `AgentDock.tsx` is 156 lines (over the 150 rule) — extract `agent/DockHeader.tsx` (identity,
side menu, collapse, close) first. `Shell.tsx` reads `useDockLayout()` and sets `data-dock-mode`,
`data-dock-side` on `.shell-body`; CSS does the rest.

### 4.4 Mobile and tablet

- **One breakpoint: 900 px** for both the bottom nav and the sheet (exported from the model, mirrored as a
  CSS custom media comment), so 721–900 px stops mixing modes. Touch targets 44 px across the whole range,
  including task card buttons.
- **Sheet as overlay**, not push: `translateY`, three snap points (closed, peek 50 %, full minus 56 px so the
  top bar stays), a grab handle, `snapSheet(height, velocity)` in the model with tests. Peek and full keep a
  minimum message area (≥ 160 px) or skip to full. Landscape phones open straight to full.
- **Bottom nav:** 8 tabs at 9 px today. Keep 4 primary (Now, Tasks, Changes, Structure) + "More" (Tags,
  Teams, Settings), labels at 11 px, badges at 11 px.
- **Top bar at 320 px:** project name truncates with ellipsis on one line; the forge icon stays on the row.
- Dock side menu hidden under 900 px: bottom is the only mode.

### 4.5 Pages

- **Tasks:** remove the empty brief panel; show the brief in the dock (Brief tab) or an overlay when a card
  is selected, so 4 columns fit at 1280 with the dock collapsed. One toolbar row (search, filters, Connect in
  a menu). Mobile: a segmented control shows one column at a time.
- **Now:** the task is the hero; drop the repeated `h1` and the "1 / 2" badges; one primary action; facts on
  one line instead of a key/value list. Composer chips on one scrolling row on mobile.
- **Changes:** files and diff in one frame; brief as a sidebar with same-size sans headings; INTENT/RISK at
  `--fs-sm` sans; cell chips spaced.
- **Code:** one split with a single divider instead of two boxes; truncated names get a `title`; tag chips on
  hover/selection.
- **Settings:** one panel, sections separated by space, sans tabs and labels, hints at 12 px `--ink-2`.

### 4.6 Standardise with tooling, not a component framework

antd (or any full component framework) stays out: `AGENTS.md` rule 3 and `docs/architecture.md` §8 forbid
it in the coding shell, the initial bundle is at 149.3 / 150 KiB gzip (measured 2026-11-30), antd brings a
CSS-in-JS runtime and its own look and theme system that would fight the six themes, and the readability
problems above are token discipline, which a framework does not enforce by itself. What standardises without
runtime cost:

- **stylelint (dev only)** with `stylelint-declaration-strict-value` on `color`, `font-size`,
  `border-radius`, `font-family`: only `var(--…)` allowed. It replaces most of the guard test in §4.1 and
  runs in `pnpm test`. Zero bundle impact.
- **Icons:** in-repo `Icon.tsx` (§4.2); `lucide-react` with per-icon imports is the fallback if the set
  grows, measured with `check-bundle.mjs`.
- **Resizable layout:** `react-resizable-panels` (headless; keyboard, collapse, persistence, min sizes) is
  worth a spike for §4.3 against the in-repo model. It sits on the initial path, so it needs budget room
  first, and an ADR if adopted.
- **Headless primitives** (Radix) only for behaviour that is hard to get right — menus, popovers, dialogs —
  and only inside lazy chunks such as the dock.

Any of these is a dependency choice: one ADR, a written size, and a bundle check in the PR.

## 5. Plan — one issue, one minimal PR, in order

| # | PR | Size | Notes |
|---|---|---|---|
| 1 | Dock bugs: reserve `PAGE_MIN`, re-clamp on resize, Escape + focus restore, arrow direction | S | Fixes the blocker first; tests in `dockWidth.test.ts` |
| 2 | Type, radius, space tokens + guard test | S | No visual change yet beyond scale snapping |
| 3 | Colour tokens, no hard-coded hex, contrast fixes per theme + AA test | S | |
| 4 | Sans for chrome, mono for code only | M | Biggest perceived change |
| 5 | `Icon` component, glyph replacement, copy fixes | M | |
| 6 | `dockLayout.ts` model: persisted, kept mounted, push/overlay, shortcut; extract `DockHeader` | M | |
| 7 | Dock side (left/bottom) and collapsed strip | M | Depends on 6 |
| 8 | Mobile: one breakpoint, overlay sheet with snap points, 4+More bottom nav, 44 px targets | M | Depends on 6 |
| 9 | Pages, one PR each: Tasks, Now, Changes, Code, Settings | S–M each | After 2–5 |

Each UI PR goes through the `designer` agent, then `adversarial-reviewer`, with screenshots at 375, 900,
1280 and 1440 px in its dogfood note, and `node scripts/check-bundle.mjs` (icons + model ≈ 2–3 KB).

## 6. Open questions for the owner

- `PAGE_MIN` 560 px — or per page (Board wider, Now narrower)?
- Bottom nav primary tabs: Now, Tasks, Changes, Code — the right four?
- Should the brief move into the dock (a Brief tab) or into an overlay on the Board?
- Floating (detached) dock: out of scope here; worth an issue later?

## 7. Not checked

Real touch gestures and on-screen keyboard on iOS; safe-area insets; browser zoom 200 %; long names, many
tasks and empty states with a live API; Structure, Teams, Tags, Welcome, Setup pages in detail; light
themes rendered (contrast is computed from tokens, not measured on screen).
