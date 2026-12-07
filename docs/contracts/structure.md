# Structure contract (`/api/structure/*`)

Source of truth: `crates/fluid-core/src/structure_view.rs`. TypeScript is generated into
`packages/contracts/src/generated`, validated by `packages/contracts/src/structure.ts`. Fixtures shared by
the Rust and TypeScript tests: `fixtures/contracts/structure-{matrix,graph,impact,unsupported}.json`.
Architecture: [../architecture.md](../architecture.md), "Structure plugin".

The types are a thin camelCase mirror of `structure-model` 0.6's output, mapped field by field in
`fluid-index/src/structure_wire.rs`: `fluid-core` must not depend on `structure-model`, and Structure's own
serde and ts-rs types use snake_case fields and carry multi-project, HTTP and RPC fields this product does
not use.

All three routes answer **200** with the same header. `state` is one of:

| state | meaning |
| --- | --- |
| `indexing` | the Model is still being built; ask again |
| `ready` | the result field (`matrix`, `graph` or `impact`) is present |
| `unsupported` | Structure itself refused the Model (it holds no language), `problem.code` is `structure_language_unsupported` |
| `failed` | `problem.code` says why: `no_project`, a Model code (`factory.*`, `scip.*`), `structure_rules_parse`, `structure_rules_unreadable`, `structure_analysis` |

`generation` is the Model generation the answer comes from; it changes when a rebuilding
`POST /api/model/refresh` changes the Model. `rulesSource` is `file` (`.structure/rules.toml`) or
`builtin` (`builtin_rules_for(Model)`: the built-in rules of every language of the Model). Cells and nodes
carry **Model entity keys**: a key is valid for `Model::by_key` and for `/api/model/*`.

## `GET /api/structure/matrix`

Each entity is classified by the rules of its own language, so a Rust, TypeScript and Python Model gives
one matrix. `languages` reports how: `dedicated` (rules written for the language: Rust, Java,
TypeScript, Pharo) or `generic` (Model containers as units, module domains, path-based layers), and how
many entities of the language could not be placed.

```json
{
  "state": "ready",
  "generation": "model:2",
  "modelLanguages": ["python", "rust", "typescript"],
  "rulesSource": "builtin",
  "matrix": {
    "languages": [
      { "language": "typescript", "tier": "dedicated", "skipped": 0 },
      { "language": "rust", "tier": "dedicated", "skipped": 0 },
      { "language": "python", "tier": "generic", "skipped": 0 }
    ],
    "layers": [{ "id": "web", "label": "web", "order": 1 }],
    "domains": ["routes.agents"],
    "cells": [
      {
        "id": "web:routes.agents",
        "layer": "web",
        "domain": "routes.agents",
        "size": 37,
        "members": ["model rust . . crates/fluid-server/src/routes/`agents.rs`/StartAgentResponse#"]
      }
    ],
    "edges": [{ "from": 0, "targets": [{ "to": 1, "weight": 3 }] }],
    "kindEdges": [{ "from": 0, "to": 1, "kind": "uses", "weight": 3 }],
    "placed": 3555
  }
}
```

`edges` and `kindEdges` index `cells`. A method or field belongs to the cell of its owner type; a Rust
`impl` block folds into its type.

## `GET /api/structure/graph`

`graph.nodes[]` are `{ key, name, kind, cell, file, line }` (placed top-level entities, `cell` is a cell
id); `graph.edges[]` are `{ from, to, kind, weight }` between node keys. `totalNodes` and `totalEdges`
count before the caps (5,000 nodes, 30,000 edges).

## `GET /api/structure/impact`

The working tree of the analysed root against the review base (`HEAD` without a review), computed by
`structure_model::impact` for the callers, three hops deep (Structure reads no depth as unbounded).
Without a change set `impact` is present and empty.

```json
{
  "state": "ready",
  "generation": "model:3",
  "modelLanguages": ["python", "rust", "typescript"],
  "rulesSource": "builtin",
  "impact": {
    "base": "HEAD",
    "changedFiles": 2,
    "deletedFiles": ["crates/fluid-core/src/legacy.rs"],
    "changedEntities": ["model rust . . crates/fluid-core/src/`diff.rs`/parse_unified_diff()."],
    "changedCells": ["domain:diff"],
    "impactedCells": [{ "id": "infrastructure:fluid-index.changes", "distance": 1 }],
    "reached": [{ "key": "model rust . . crates/fluid-core/src/`diff.rs`/tests/detects_added_files().", "name": "detects_added_files", "cell": "domain:diff", "distance": 1 }],
    "reachedTotal": 1,
    "unplacedKeys": []
  }
}
```

The changed keys are the entities whose source range contains an added line; Structure maps each to its
placed owner. A file that only lost lines (deleted, or trimmed) seeds nothing: its path is listed in
`deletedFiles` (sorted; it counts in `changedFiles`). Untracked files are not in `git diff`, so they are
not seeds. `reached` is capped at 1,000 entries; `reachedTotal` is the number of reached entities before
the cap (it exceeds `reached.length` when the cap bites); `impactedCells` covers all of them.

## Unsupported Model

```json
{
  "state": "unsupported",
  "generation": "model:2",
  "modelLanguages": [],
  "problem": {
    "code": "structure_language_unsupported",
    "message": "no supported language in the model (languages: )"
  }
}
```

## Plugin manifest

Registered in the plugin registry, listed in `GET /api/setup/status` under `availablePlugins`:
`id: "structure"`, `kind: "analysis"`, `capabilities: ["matrix", "graph", "impact"]`,
`slots: ["review.tab"]`, `entry: "structure-model"`, `permissions: ["workspace:read"]`.
