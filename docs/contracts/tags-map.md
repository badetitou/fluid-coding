# Architectural map (`tags.map`)

ADR-0081. Rust source: `crates/fluid-core/src/tags_map.rs`; zod: `packages/contracts/src/tags-map.ts`;
fixture: `fixtures/contracts/tags-map.json` (parsed by both sides).

## Review tab

The map is the built-in View `architectural-map` (slot `review.tab`, title "Map"): renderer
`architectural-map`, binding `{ "analysis": "tags", "result": "map" }`, required capability `analysis:read`.
Its tab sits after Graph on the review bar and is drawn in the review shell. The binding is the contract; the
renderer posts the request body itself, because `tags.map` takes parameters that a `plugin-result` GET cannot
send. Switching the `tags` analysis off removes the tab.

`POST /api/analysis/tags/map`, JSON body, answers 200 with a typed `state` like `/api/structure/*`
(`indexing`, `ready`, `failed` with `problem.code`). A body that is not a valid request is 422.

```json
{ "roots": [], "expanded": ["crate:model-core"], "mode": "containment" }
```

- `roots`: entity keys to start from; empty is every workspace crate (or the top-level directories when the
  project has no `Cargo.toml` package). A root inside another root is dropped; an unknown key is ignored.
- `expanded`: keys of containers whose children are drawn. Unknown keys are ignored.
- `mode`: `containment` (nested boxes) or `tag` (one node per tag).

The answer carries `map.nodes` (parents before children), `map.edges`, `map.roots`, `map.changedRoots`
(roots the current diff touches, for the "changed" seed) and `map.capped`.

Invariants:

- A node is a drawn box. `parent` is set only when the parent is drawn too. `expandable` means children exist
  and are not drawn (a collapsed container, or an expansion left out by the 1,500-node cap).
- An edge joins two drawn nodes and sums the weights of every relation lifted to them (occurrence sites, at
  least one). No edge joins a node and one of its containers; direction is kept.
- Keys: a Model entity key, `crate:<name>` for a crate, `tag:<tagId>` for a tag node (`tag:untagged` for the
  entities with no tag). A directory and a file are `module`; fields and constants are not nodes.
- `tags`: own first, then `inherited` from containers; at most one entry per `tagId`. `origin` is one of
  `own`, `inherited`, `rule`, `provided`.
- `changedCount` counts changed entities inside (a node holding a changed child does not count itself);
  `changed` is `changedCount > 0`.
- Tag mode: `size` is the number of members, `parent` is never set, nothing is `expandable`.
