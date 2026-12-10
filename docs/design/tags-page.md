# Tags page

Status: built, 2026-12-10 ([ADR-0070](../decisions/ADR-0070-tag-manager.md)). Route `/tags`, under More in the
rail. The visual and behavioural reference is `docs/design/tag-definition-mockup.html` (on the
`claude/entity-tagging-graph-2230b4` branch); this page follows it, with the differences below.

## Layout

A providers card on top (providers and the plugins that read tags), then three columns: concepts and tags
(left), the editor (middle), the preview (right). Below 980 px of page width the columns stack. Source:
`apps/web/src/pages/tags/`.

## Behaviour

- The editor edits a working copy. **Save** sends it whole (`PUT /api/tags`); the server validates it and
  refuses it with every problem (`tags_invalid`), which the page lists and marks on the rule or tag it names.
  **Discard** restores the saved copy. Provider switches and **Adopt** act on the server at once: Adopt waits
  until the working copy is saved or discarded.
- **Preview this rule** asks the server (`POST /api/tags/preview`) about the rule as typed. A bad glob or
  regex is a message in the preview, not a failure. Rule counts beside each rule are those of the saved rule.
- The counts, conflicts, "matched by no tag" and orphans in the preview come from `GET /api/tags/report`
  and describe the **saved** definitions; the page says so while there are unsaved changes.
- Provided concepts and tags, and generated tags, are read-only. A failed provider keeps its last tags and is
  marked stale; a disabled one is listed but not applied.
- Keyboard: every control is a button, field or select in reading order; the current concept or tag carries
  `aria-current`; errors are `role="alert"`; the preview is an `aria-live` region; dialogs close on Escape.
- Colours are `--tag-*` tokens in `tags.css`, light and dark through `light-dark()`; each tag also has a
  pattern cue. Hollow means inherited, filled means owned (`TagBadge`, `TagSwatch`).

## Differences from the mock

- No "Own vs inherited" entity tree in the preview: it needs an entity-tree endpoint that does not exist yet.
- Preview counts are for the saved definitions, not the working copy; only a single rule is previewed live.
- Assigning or excluding an entity takes its Model key as text and checks it exists; there is no entity picker.
- No "Conflict" or "Keyboard-only" mock-state selector: those are review aids, not product UI.
