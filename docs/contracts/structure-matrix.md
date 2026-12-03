# Structure matrix contract

Status: accepted with the Structure binary bridge (ADR-0061). Rust owns the wire shape in
[`fluid-core/src/structure_matrix.rs`](../../crates/fluid-core/src/structure_matrix.rs); the
[`StructureMatrix`](../../crates/fluid-core/src/structure_matrix.rs) types validate Structure's
`matrix.json`, and [`fixtures/contracts/structure-matrix.json`](../../fixtures/contracts/structure-matrix.json)
is consumed by both the Rust and TypeScript tests. The rendered example lives in
[`structure-matrix.example.json`](./structure-matrix.example.json).

The names stay snake_case because this contract mirrors `structure analyze`'s JSON. The HTTP route
`GET /api/structure/matrix` serves it unchanged, so the web page reads the same shape the bridge validates.

## Example

```json
{
  "project": "fluid-sample",
  "language": "java",
  "layers": [
    { "id": "entry", "label": "Entry", "order": 0 },
    { "id": "business", "label": "Business", "order": 1 },
    { "id": "persistence", "label": "Persistence", "order": 2 },
    { "id": "model", "label": "Model", "order": 3 }
  ],
  "domains": ["account", "billing", "catalog"],
  "cells": [
    { "id": "entry:account", "layer": "entry", "domain": "account", "files": 1, "symbols": 1 },
    { "id": "business:account", "layer": "business", "domain": "account", "files": 1, "symbols": 1 },
    { "id": "business:billing", "layer": "business", "domain": "billing", "files": 1, "symbols": 1 },
    { "id": "persistence:account", "layer": "persistence", "domain": "account", "files": 1, "symbols": 1 },
    { "id": "model:catalog", "layer": "model", "domain": "catalog", "files": 1, "symbols": 1 }
  ],
  "edges": [
    { "from": 0, "targets": [[1, 2]] },
    { "from": 1, "targets": [[3, 1], [4, 1]] },
    { "from": 3, "targets": [[4, 1]] }
  ],
  "http_edges": [{ "from": 0, "targets": [[3, 1]] }],
  "rpc_edges": [{ "from": 1, "targets": [[3, 1]] }],
  "stats": { "files": 5, "symbols": 12, "edges": 4, "elapsed_ms": 18 },
  "warnings": ["one source file has no package declaration"],
  "generation": 42,
  "domain_tree": [
    { "label": "account", "domain": "account", "size": 3, "children": [] },
    { "label": "billing", "domain": "billing", "size": 1, "children": [] },
    { "label": "catalog", "domain": "catalog", "size": 1, "children": [] }
  ]
}
```

`projects` is present only for a multi-root matrix. `http_edges`, `rpc_edges`, `warnings` and
`domain_tree` are omitted when empty; `generation` is omitted when zero. `StructureMatrix` accepts
unknown top-level fields so an additive Structure release still reads; the nested objects
(`StructureProject`, `StructureLayer`, `StructureCell`, `StructureEdgeGroup`,
`StructureMatrixStats`, `StructureDomainNode`) use `deny_unknown_fields`, so a change there is a
contract change.

## Cell identity

- A cell id is exactly `<layer>:<domain>`. It is not derived from `MatrixSpec`, a file path or row
  order; the Structure classifier is the only source of layer and domain (ADR-0062). Today
  `/api/impact` still classifies from `MatrixSpec` until the migration in ADR-0062 lands.
- Membership (which symbol is in which cell) is not in the raw matrix. `analyze` gives only `size`
  per cell and no symbol keys, so the join that fills `CodeMatrix.symbolKeys` and the impact cells
  needs an upstream Structure output (ADR-0062 decision 4, step M1).
- `StructureCell.symbols` is the number of top-level symbols in the cell; it deserializes Structure's
  raw `size` field. Structure's `cell_symbols` command paginates that list. It is not
  `stats.symbols`, which counts every member (methods, fields and so on).
- `StructureCell.files` is optional because the raw Structure matrix does not attribute files to
  cells: it counts symbols. An adapter that has the symbol files can fill it; when every cell has a
  value, `StructureMatrix::validate` requires their sum to equal `stats.files`. The shared fixture
  has one source file and one top-level symbol per cell, so both totals are 5.
- `stats.files` counts source files, not cells. A project with several top-level symbols in one file
  has more classified symbols than files; read `stats.files` for the file total.

## Invariants

- Cells are non-empty (`symbols > 0`) and unique. Empty cells are not emitted, not filled with
  zeroes. When `files` is present it is positive.
- `layers` is sorted by `order`, ties by id; `domains` is sorted lexicographically, and every
  declared domain has at least one cell.
- `cells` is sorted by (layer order, layer id, domain) so two analyses of the same graph serialize
  identically.
- Each cell's `layer` and `domain` are declared, and its id is their exact join.
- When every cell carries `files`, their sum equals `stats.files`.
- `edges`, `http_edges` and `rpc_edges` group targets by increasing cell index. Every source and
  target is inside `cells`, and every weight is positive.
- `StructureMatrix` has no I/O, clock or randomness and compiles for `wasm32-unknown-unknown`.

## Tests

- Rust: `crates/fluid-core/src/structure_matrix/validation.rs` validates the shared fixture, while
  `crates/fluid-core/src/structure_matrix_tests.rs` round-trips it, checks the ordering, file-total
  and empty-cell invariants, and rejects nested unknown fields.
- TypeScript: `packages/contracts/src/structure-matrix.test.ts` parses the same fixture with the
  generated `StructureMatrix` type and its zod boundary schema. Regenerate types with
  `pnpm contracts:gen`.
