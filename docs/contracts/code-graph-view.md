# Code graph view contract

Status: accepted for the Structure graph tab (#238). Rust owns the wire shape in
[`fluid-core/src/graph_view.rs`](../../crates/fluid-core/src/graph_view.rs); the TypeScript types are
generated into `packages/contracts/src/generated/` (`pnpm contracts:gen`), and the boundary schema lives in
[`packages/contracts/src/code-graph-view.ts`](../../packages/contracts/src/code-graph-view.ts). The shared
fixture is [`fixtures/contracts/code-graph-view.json`](../../fixtures/contracts/code-graph-view.json).

## Route

`GET /api/code-graph` returns the active workspace's `CodeGraph` projected onto nodes and index edges. It is
built once per generation from the snapshot's graph and matrix spec, then cached as serialized JSON; a
request is a byte copy. It does not depend on a review target. Without a project the demo workspace is
served, as for the other read routes.

The web app reads `GET /api/impact` for the overlay. The node's `cell` is the same `<layer>:<domain>` id
that `/api/matrix` and `/api/impact` use, so the overlay joins on `cell` and never on a second identity.

## Example

```json
{
  "generation": "fixture-gen-1",
  "nodes": [
    {
      "key": "src/tags/TagService.ts#TagService",
      "name": "TagService",
      "kind": "class",
      "file": "src/tags/TagService.ts",
      "line": 4,
      "cell": "business:tags",
      "external": false,
      "inDegree": 2,
      "outDegree": 1
    }
  ],
  "edges": [{ "from": 0, "to": 1, "kind": "calls" }],
  "unresolvedEdges": 1
}
```

The full example is the shared fixture.

## Fields

- `nodes[i]`: one entity of the `CodeGraph`. `kind` is the entity kind (`class`, `method`, `unknown`, …);
  `file` and `line` (start line, in the unit the provider reports) are `null` when the provider has no location; `cell` is `null` when
  the matrix spec does not assign the entity (external or unclassified symbols).
- `nodes[i].inDegree` and `outDegree`: the number of resolved edges that end or start at the node. The client
  shows them; it does not count edges.
- `edges[j]`: a relation. `from` and `to` are indices into `nodes`; `kind` is the relation kind.
- `unresolvedEdges`: relations with an endpoint that is not a node. They cannot be drawn and are counted here,
  never dropped silently.

## Invariants

- Node order is the `CodeGraph` entity order, so two projections of the same graph serialize identically.
- Every edge index is `< nodes.length`.
- The sum of `outDegree` and the sum of `inDegree` both equal `edges.length`.
- A duplicate entity key keeps every node; a relation resolves to the first node with its key.
- The projection is pure (`fluid-core`, no I/O) and compiles for `wasm32-unknown-unknown`.
- Unknown top-level or node fields are refused by the boundary schema (`.strict()`), so a change is explicit.

## Budget

`cargo bench -p fluid-core --bench graph_view` projects 20k entities and 60k relations in about 5 ms
(one-off per generation, not per request). The cached response is a byte copy.

## Tests

- Rust: `crates/fluid-core/src/graph_view.rs` covers the projection, the unresolved count, the degrees, the
  JSON shape and the shared fixture's invariants. `crates/fluid-server/src/routes/code_graph.rs` checks the route
  on the demo workspace and the cached response.
- TypeScript: `packages/contracts/src/code-graph-view.test.ts` parses the fixture, checks the degrees and
  rejects an out-of-range edge and an unknown field.
