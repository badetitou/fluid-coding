# Review view shell

Every View plugin of the review bar (`review.tab`, ADR-0064, ADR-0066) renders its answer inside one
shell, `apps/web/src/components/view/ViewShell.tsx`. A renderer supplies content, never chrome.

## What the shell draws

| Region | What goes there | Example |
| --- | --- | --- |
| header | one muted `summary` line, `actions` (pills, buttons) and the view's settings | the change reaches line; `Run again`; `Maximize`; `Edges` |
| toolbar | filters and secondary controls | domain filter, language select, expand/collapse groups |
| body | the answer, and its empty states | the diff, the grid, the graph, the findings |

There is **no in-page title**: the review bar already names the tab (`Changes`, `Structure`, `Graph`,
`AI review`). A tab does not repeat its name, and no tab prints its provenance (rules source, language
tiers, placed count, Model generation) above the answer: that is a plugin detail, not review content.

## Declaring settings

A view passes `settings: ViewSetting[]` to the shell. The shell draws them as the last thing in the
view's header, right of its actions. A view never grows its own checkboxes in a toolbar.

Up to three switches sit **inline**, so the settings of a tab are visible at a glance on a wide screen
and need no click:

```ts
// pages/structure/GraphView.tsx
settings={[
  { kind: 'toggle', id: 'edges', label: 'Edges', checked: showEdges, onChange: setShowEdges },
  { kind: 'toggle', id: 'impact-overlay', label: 'Impact overlay', checked: live,
    disabled: !hasMarks, reason: 'Nothing changed to overlay', onChange: setOverlay },
]}
```

Past that many, a row of switches would crowd the header and wrap under the summary, so they fold into
one closed-by-default **View options** dropdown (a native `<details>`) showing how many are on. The
limit is `MAX_INLINE_SETTINGS` in `components/view/viewSetting.ts`, and `settingsLayout()` decides the
two layouts; a view does not choose.

- `ViewSetting` is a typed union (`components/view/viewSetting.ts`); a new control is a new variant,
  not an escape hatch. Only `toggle` exists today.
- `id` is stable inside the view and is the React key.
- `disabled` carries `reason`, shown as the control's title, so a switch that cannot do anything says
  why instead of disappearing.
- Every setting is a checkbox with `role="switch"` and its label, inline or in the dropdown, so the
  keyboard and a screen reader reach it either way.

The shell is UI only. A setting that must survive a restart or reach the kernel is a plugin setting
(`/api/plugins/settings`, ADR-0060), not a `ViewSetting`.

## Empty and status states

A view that has nothing to draw still renders `ViewShell` with an `EmptyState` body, so padding and
width match the other tabs. Loading, indexing, unsupported and failure states keep their existing
components (`StructureStatus`, `PluginResultStatus`, `OnDemandStatus`) inside the shell.
