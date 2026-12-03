# Structure contract (`/api/structure/*`)

Source of truth: `crates/fluid-core/src/structure_view.rs`. TypeScript is generated into
`packages/contracts/src/generated`, validated by `packages/contracts/src/structure.ts`. Fixtures shared by
the Rust and TypeScript tests: `fixtures/contracts/structure-{matrix,graph,impact,unsupported}.json`.
Architecture: [../architecture.md](../architecture.md), "Structure plugin".

All three routes answer **200** with the same header. `state` is one of:

| state | meaning |
| --- | --- |
| `indexing` | the Model is still being built; ask again |
| `ready` | the result field (`matrix`, `graph` or `impact`) is present |
| `unsupported` | the Model holds a language Structure cannot classify; `skippedLanguages` names them |
| `failed` | `problem.code` says why: `no_project`, a Model code (`factory.*`, `scip.*`), `structure_rules_parse`, `structure_rules_unreadable`, `structure_analysis` |

`generation` is the Model generation the answer comes from; it changes when a rebuilding
`POST /api/model/refresh` changes the Model. `rulesSource` is `file` (`.structure/rules.toml`) or `builtin`.
Cells and nodes carry **Model entity keys**: a key is valid for `Model::by_key` and for `/api/model/*`.

## `GET /api/structure/matrix`

```json
{
  "state": "ready",
  "generation": "model:2",
  "modelLanguages": ["typescript"],
  "analysedLanguage": "typescript",
  "skippedLanguages": [],
  "rulesSource": "file",
  "matrix": {
    "layers": [{ "id": "ui", "label": "ui", "order": 0 }],
    "domains": ["account"],
    "cells": [
      {
        "id": "ui:account",
        "layer": "ui",
        "domain": "account",
        "size": 1,
        "members": ["model typescript . . src/account/`account.component.ts`/AccountComponent#"]
      }
    ],
    "edges": [{ "from": 0, "targets": [{ "to": 2, "weight": 1 }] }],
    "kindEdges": [{ "from": 0, "to": 2, "kind": "call", "weight": 1 }],
    "placed": 5
  }
}
```

`edges` and `kindEdges` index `cells`. A method or field belongs to the cell of its owner type.

## `GET /api/structure/graph`

`graph.nodes[]` are `{ key, name, kind, cell, file, line }` (placed top-level entities, `cell` is a cell
id); `graph.edges[]` are `{ from, to, kind, weight }` between node keys. `totalNodes` and `totalEdges`
count before the caps (5,000 nodes, 30,000 edges).

## `GET /api/structure/impact`

The working tree of the analysed root against the review base (`HEAD` without a review). Without a
change set `impact` is present and empty.

```json
{
  "state": "ready",
  "generation": "model:2",
  "modelLanguages": ["typescript"],
  "analysedLanguage": "typescript",
  "skippedLanguages": [],
  "rulesSource": "file",
  "impact": {
    "base": "HEAD",
    "changedFiles": 1,
    "changed": ["model typescript . . src/account/`account.service.ts`/AccountService#"],
    "reached": [{ "key": "model typescript . . src/account/`account.component.ts`/AccountComponent#", "name": "AccountComponent", "cell": "ui:account", "distance": 1 }],
    "cells": [{ "cell": "ui:account", "changed": 0, "reached": 1, "minDistance": 1 }]
  }
}
```

`changed` holds the placed entities whose source range contains an added line (the whole file's entities
when it only lost lines). Untracked files are not in `git diff`, so they are not seeds. `reached` is
capped at 1,000 entries; `cells` counts all of them.

## Unsupported Model

```json
{
  "state": "unsupported",
  "generation": "model:2",
  "modelLanguages": ["python", "rust", "typescript"],
  "skippedLanguages": ["python", "rust"],
  "problem": {
    "code": "structure_language_unsupported",
    "message": "Structure cannot classify python, rust; the Model also holds typescript and cannot be filtered per language."
  }
}
```

## Plugin manifest

Registered in the plugin registry, listed in `GET /api/setup/status` under `availablePlugins`:
`id: "structure"`, `kind: "analysis"`, `capabilities: ["matrix", "graph", "impact"]`,
`slots: ["review.tab"]`, `entry: "structure-model"`, `permissions: ["workspace:read"]`.
