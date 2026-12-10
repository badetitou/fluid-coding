# ADR-0067 — Inspect an entity: one kernel endpoint, sections contributed by plugins

- Status: proposed
- Date: 2026-12-08
- Deciders: Benoit
- Builds on: ADR-0064 (kernel ports), ADR-0066 (display shapes, review input). Mockup:
  `docs/design/inspector-mockup.html`.

## Context

Each view draws its own entity details (`NodeDetails`, `CellInspector` under `pages/structure/`), driven by
its own selection. Nothing is shared across views, no route answers "what is known about entity K", and the
planned tagging feature (tags on entities and containers, inherited by children) needs one place to show and
edit tags from any view.

## Decision

### 1. Identity

The identity of an inspected thing is the **Model entity key** (`docs/contracts/wire.md`, "Stable keys").
Every Model entity has one, containers included (namespace, module, file), with `parent()` and `children()`.
A key is not stable across renames or moves; a tag stored on a key may be lost then (accepted). A cell id
(`<layer>:<domain>`) is not an entity and is not inspectable here. Answers are cached by `(generation, key)`.
The Model is the one of the active task worktree.

### 2. One endpoint, sections from plugins

`GET /api/inspect?key=<entity key>` is the only entry point. The kernel resolves the key against the Model,
builds the header (name, kind, container path, `file:line`) and the tags section itself, then asks each
plugin that declares the capability for its sections, and returns the sections as they complete (SSE, or
one JSON answer per section id; see open points). A plugin never sees another plugin's section.

- **Capability.** An Analysis plugin declares in its manifest `inspect: { sections: [{ id, title, kinds? }] }`.
  `kinds` limits it to entity kinds (`method`, `struct`, `namespace`, ...); absent means all. A plugin
  without the field is never asked.
- **Call.** A new result kind `entity.section` on the Analysis port: params `{ key, kind, root, generation }`,
  answer `{ state, data }` where `data` is one of the ADR-0066 display shapes (`metrics`, `table`, `groups`
  with `scope`, `shown`/`total`, `approximate`). Same runtimes, limits and typed failures as `analysis/run`;
  a timeout or failure becomes a per-section problem, never a failed endpoint.
- **Built-in sections.** `structure` (layer, domain, cell), `model` (edges), review state, `ai-review`
  findings (on demand, shows "run" rather than starting a run).
- **Registry.** The kernel orders sections by manifest order; ids are unique per plugin.

### 3. Tags are a kernel section

Tags are stored in `.fluid/` (rule 9) and written only by the kernel (`PUT`/`DELETE /api/tags`). A tag is
direct, inherited (a container's tag shown on its children, from the containment tree) or rule-derived
(a rule such as a path-prefix match re-evaluated on each Model generation; read-only in the window). Plugins
may read tags as an input; they never write them. The tagging feature owns storage, rules and the map; this
ADR only fixes where the edit action sits (header of the window) and the section shape.

### 4. Web: a decoupled component

`apps/web/src/inspector/` owns the floating window, the section renderers and one store
`inspect(key, anchor)`. A view imports only `inspect`; the inspector imports no view. It draws sections
with the existing `plugin-result` renderer. The context menu (Inspect, Tag, Copy key, Show in graph) is
shared. No client-side graph recomputation; the window only renders `/api/inspect`.

## Consequences

- A new manifest field, one result kind, one route: contracts change in Rust, `packages/contracts`,
  fixtures and both sides' tests (rule 11); `docs/contracts/process-plugins.md` gains `entity.section`.
- `fluid-core` gains the manifest field and wire types only; I/O stays in `fluid-server`.
- Budget: the endpoint has a per-section timeout and an overall cap; the window is lazy-loaded (bundle
  budget, ADR-0053).

## Open points

- Streaming (SSE per section) or one answer with per-section states.
- Whether containers of a non-Rust language give a usable "crate" for rules (rules key on path for now).
- Opening the window from a diff chip or a finding: the anchor and key come from the item.

## Suggested split (one issue, one PR each)

1. Wire types, manifest field, `GET /api/inspect` with header and built-in `model`/`structure` sections.
2. `apps/web/src/inspector/`: store, window, context menu, section renderers; wire the Graph view.
3. `entity.section` for process and wasm plugins, with the reference fixtures.
4. Tags section, once the tagging feature lands its storage.
