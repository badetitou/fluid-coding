# ADR-0081 — The architectural map: containment, lifted relations and tags

- Status: proposed
- Date: 2026-12-10
- Deciders: Benoit
- Builds on: ADR-0063 (Model, Structure as a library), ADR-0064 (kernel ports). Mock:
  `docs/design/architectural-map-mockup.html`. The tag service (concepts, rules, `POST /api/tags/resolve`)
  has its own ADR; this one only reads tags through a trait.

## Context

Structure's matrix and graph answer "which layer and domain is this in". Nothing answers "what is in this
crate, and what does it talk to", the Moose-style architectural map: entities as nested boxes, relations
between them, tags as badges, the current diff on top. Three things are missing:

- **Containment.** `ModelIndex` keeps every entity's parent (and `children`, `ancestors`), but the Structure
  graph keeps only classified top-level entities. A Rust workspace has no crate entity in the Model at all.
- **Relations at the drawn level.** The map shows a crate as one box, then a module, then its functions; each
  relation has to be lifted to what is visible, with its weight summed, and that is graph work, so it is the
  server's (Non-negotiables 1 and 8). No client-side recomputation.
- **Tags.** Another agent builds the project tag service. The map must not wait for it.

## Decision

1. **One new Analysis result, `tags.map`, on a built-in `tags` plugin** (`fluid-server/src/tags_map_service.rs`,
   manifest id `tags`, capability `map`). It takes parameters, so `AnalysisRequest` gains `params` (the JSON
   body of a `POST`) and `AnalysisError` gains `InvalidRequest` (HTTP 422). The route is
   `POST /api/analysis/{id}/{result}`, next to the existing `GET`; nothing names the plugin in a route.
2. **Wire types are Rust structs in `fluid-core`** (`tags_map.rs`, ts-rs, zod in `packages/contracts`,
   fixture `fixtures/contracts/tags-map.json`):
   request `{ roots: [key], expanded: [key], mode: "containment" | "tag" }`; response nodes
   `{ key, name, kind, parent, file, tags: [TagRef], expandable, changed, changedCount, size }` and lifted
   edges `{ from, to, weight }`, plus `roots`, `changedRoots` (for the "changed" seed) and `capped`.
   Empty `roots` means the default seed: every workspace crate.
3. **The tree is built in `fluid-index`** (`tags_map_graph.rs`), once per Model generation, from the Model's
   own `parent` links; no language knowledge beyond three display rules: a crate is the directory of a
   `Cargo.toml` with a `[package]` (it replaces its directory and `src`), fields and constants stand for
   their holder, an `impl X` stands for the type `X`. Relations are aggregated between nodes once, with the
   weight Model's `quotient` uses (occurrence sites, at least one). A request then walks the visible nodes
   and lifts each relation to the nearest visible ancestor, dropping pairs where one contains the other.
   Structure and its graph are untouched. A containment map holds at most 1,500 nodes; an expansion that
   would exceed it is left out and `capped` says so.
4. **Group by tag** returns one node per tag (`tag:<tagId>`, plus `untagged`), `size` = members, and edges
   that sum the relations between members of two different tags.
5. **Tags come through a `TagSource` trait** (`fluid-index/src/tags_map_source.rs`:
   keys to `TagRef { tagId, conceptId, origin: own | inherited | rule | provided }`). A source answers what
   is assigned to the key itself; the map carries a container's tags down as `inherited`. Until the tag
   service lands, `CrateTagSource` gives each crate its own `crate:<name>` tag. Plugging the service in is
   one line, where `TagsMapPlugin::new` builds its source.
6. **Changed** entities are those with an added line in the diff against the review base (`HEAD` without
   one), read like Structure's impact. A node holding a changed child is not counted itself, so a change
   counts once at the deepest level; `changedCount` sums it up the tree.
7. **The map is a review tab.** Cytoscape.js (compound nodes) is a lazy chunk, outside the 160 KB initial
   budget like `@xyflow/react`. It lays out and draws what the server returned, inside the review shell
   (`ViewShell`), not on its own page.
8. **Contract.** The map is a View of slot `review.tab` (ADR-0066 review bar, ADR-0064 R4e): built-in id
   `architectural-map`, title "Map", renderer `architectural-map` (a new `ReviewTabKind`, zod enum in
   `packages/contracts/src/review-tabs.ts`), binding `{ analysis: "tags", result: "map" }`, capability
   `analysis:read`. `tags.map` is added to the built-in results so `plugin-result` does not draw it. The tab
   is listed after Graph. Switching the `tags` analysis off removes the tab (`builtin_views_reading`). The old
   `/map` route redirects to `/review/architectural-map`; the More menu no longer lists it.

## Consequences

- The map costs the size of the map: on this repository (14,018 entities, 7,925 nodes) the per-generation
  build is about 3.6 ms, a collapsed answer 0.53 ms, one crate expanded 0.66 ms, by tag 2.0 ms
  (`cargo bench -p fluid-index --bench tags_map`).
- Only Rust crates are recognised as roots. For another language the default seed is the top-level
  directories. A crate manifest read is plain I/O in `fluid-index`; a non-`[package]` manifest is ignored.
- The tree and diff counts are cached per generation (and base) in the service, like Structure's impact.
- `POST /api/analysis/{id}/{result}` is open to any analysis; a process or wasm plugin simply ignores
  `params` today.
- The tag colours and labels are the web's: a `TagRef` has no display name, so the page derives the label
  from the tag id until the tag service provides definitions.
