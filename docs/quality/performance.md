# Performance budgets — FAF

**Fast as Fuck** is a product requirement. These budgets are release gates. Measure before optimizing;
record the result in the PR.

## Budgets

| Path | Budget | How |
| --- | --- | --- |
| Cached matrix API p95 | < 20 ms | `cargo bench -p fluid-core` + local smoke |
| Impact, 100k LOC graph p95 | < 100 ms | criterion fixture |
| Incremental re-index, one file | < 2 s | integration test with a temp repo |
| Cold server start, small repo | < 150 ms | `hyperfine ./target/release/fluid-server --check` |
| First contentful paint, local | < 300 ms | Playwright trace, throttled CPU 4× |
| Initial JS, gzip | < 150 KB | `scripts/check-bundle.mjs` |
| Map at 5,000 cells | 60 fps pan/zoom | Playwright + requestAnimationFrame trace |
| Memory, 1M LOC | < 300 MB | RSS after index and 100 requests |
| Idle CPU | ~0% | no polling; SSE only while a job runs |

WASM adds: one transfer of the graph per generation, no per-cell crossing, worker-owned instance,
and a hard cap of 50 ms main-thread work per interaction.

## Rules

1. No N+1 requests. Batch by generation or selection.
2. No graph computation in React. The server or wasm worker computes; the client renders.
3. Virtualize lists over 100 rows and draw only visible map cells.
4. Stream long jobs with SSE; return a job id immediately.
5. Cache by `(generation, query)`; bump generation on any index mutation.
6. Avoid JSON round-trips in hot loops; use typed structs and borrowed slices in Rust.
7. No new UI dependency without a bundle-size note in the PR.
8. A regression over budget blocks the release unless an ADR records the exception.

## Current baseline

Not measured yet. The scaffold has no benchmark harness. First task: add criterion benches for
`build_matrix` and `analyze_impact`, and the bundle check after the first web build.
