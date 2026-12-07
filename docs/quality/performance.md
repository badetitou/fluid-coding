# Performance budgets — FAF

**Fast as Fuck** is a product requirement. These budgets are release gates. Measure before optimizing;
record the result in the PR.

## Budgets

| Path | Budget | How |
| --- | --- | --- |
| Cached Structure matrix API p95 | < 20 ms | local smoke on a cached generation |
| Structure classify + matrix + graph, full Model | < 150 ms (measured ~32 ms) | `cargo bench -p fluid-index --bench structure_matrix` |
| Incremental Model update, one file | < 2 s | `cargo test -p fluid-index --release measure_on_this_repository -- --ignored --nocapture` |
| Cold server start, small repo | < 150 ms | `hyperfine ./target/release/fluid-server --check` |
| First contentful paint, local | < 300 ms | Playwright trace, throttled CPU 4× |
| Initial JS, gzip | < 160 KB (ADR-0053) | `scripts/check-bundle.mjs` |
| Map at 5,000 cells | 60 fps pan/zoom | Playwright + requestAnimationFrame trace |
| Session graph build, 10k spans p95 | < 20 ms | criterion bench for `build_session_graph` |
| Analysis canvas, 300 visible nodes | 60 fps pan/zoom | Playwright + requestAnimationFrame trace |
| Memory, 1M LOC | < 300 MB | RSS after index and 100 requests |
| Idle CPU | ~0% | no polling; SSE only while a job runs |

The `@xyflow/react` v13 chunk for the lazy `/analysis` route is excluded from the 160 KB initial JS
budget; its gzip size is still recorded in the PR when the chunk lands.

WASM plugins (ADR-0064 R4h) run in the server under fuel, memory, wall-clock and size limits; the Model
snapshot is copied once per call. wasmtime adds 5.9 MB (+31%) to the release server binary.

## Rules

1. No N+1 requests. Batch by generation or selection.
2. No graph computation in React. The server computes; the client renders.
3. Virtualize lists over 100 rows and draw only visible map cells.
4. Stream long jobs with SSE; return a job id immediately.
5. Cache by `(generation, query)`; bump generation on any index mutation.
6. Avoid JSON round-trips in hot loops; use typed structs and borrowed slices in Rust.
7. No new UI dependency without a bundle-size note in the PR.
8. A regression over budget blocks the release unless an ADR records the exception.

## Current baseline

### Project Model (ADR-0063 R3, `badetitou/model` 0.12.0)

Measured on this repository (about 800 files: Rust, TypeScript, JS, Python) on an Apple-silicon Mac,
release build, SCIP off (tree-sitter only, relations by name), with
`cargo test -p fluid-index --release measure_on_this_repository -- --ignored --nocapture`:

| Step | Result |
| --- | --- |
| Full build, empty fragment cache | 0.94 s |
| Full build, warm fragment cache (`.fluid-coding/cache/model/`) | 0.45 s |
| Entities / relations | 9,082 / 10,988 (languages: python, rust, typescript; 0.12 adds TypeScript `declared_type` relations) |
| Update, nothing changed | about 11 ms (no re-hash of unchanged files) |
| Update, one file touched, from `git status` paths (`update_paths`) | about 141 ms (budget: < 2 s) |
| Update, one file touched, full walk (`update`) | about 156 ms |
| Analysis (cycles, degrees, unused) | about 0.7 ms |

SCIP was not measured: `rust-analyzer` and `scip-typescript` are not installed on the measuring machine.

### Structure on the Model (ADR-0063 R3, `structure-model` 0.6.0)

`cargo bench -p fluid-index --bench structure_matrix`, on this repository's full Model (all languages,
9,082 entities, 10,988 relations).

| Step | Result | Budget |
| --- | --- | --- |
| classify + matrix (members, kind edges) + graph | about 32 ms, 361 cells | < 150 ms |
| Impact of a change set (`structure_model::impact`, 3 hops) | 25 ms for a 33-file change, 59 ms for 308 files, 156 ms for 1,033 files (diff plus propagation, release; ignored test `impact_timing_on_this_repository`) | < 50 ms on a 20-file change |

Change Shape (`change-shape.groups`, #291) adds a pure grouping over the impact's changed entities (3 per
file here). Budget < 10 ms for 1,000 changed files. Release timing, ignored test
`change_shape_timing_for_a_thousand_files` (`cargo test -p fluid-core --release change_shape_timing --
--ignored --nocapture`): 1,000 files over 700 cells 3.5 ms without review and 3.3 ms with one (85 KB and
174 KB of JSON); 1,000 files in one cell 1.3 / 1.5 ms; 1,000 files over 30 layers 2.1 ms. The non-ignored
tests assert the caps (20 layers, 500 cells, 200 files per cell, "N of M" counts, answer under 1 MiB) for
all three shapes. The impact call it sits on is the 156 ms row above.

Blast Radius (`blast-radius.annotations`, #294) walks backward from each changed entity over calls and
references (3 hops, at most 200 entities visited per entity, "200+" beyond). Budget < 100 ms for a
1,000-file change. Release timing, ignored test `blast_radius_timing_for_a_thousand_files` (`cargo test -p
fluid-index --release blast_radius_timing -- --ignored --nocapture`): 3,000 changed entities, each reached by
5 direct callers plus a 15,000-caller hub (every walk hits the cap): 32 ms, 2,000 of 3,000 chips shown (`MAX_CHIPS`), 536 KB of JSON; the listed chips are also capped at 900 KiB, and a non-ignored test asserts the worst-case answer stays under 1 MiB
(1,000 per-entity visits instead of 200 measured 181 ms, hence the cap). The impact call it sits on is the
156 ms row above.

The bundle check is `node scripts/check-bundle.mjs` after `pnpm build` (143.3 KiB of 160 KiB at R4e).

The canvas gate is **not measured yet**; it stays a target until the Playwright rAF trace runs during
dogfood. A first criterion run of `build_session_graph` on 10k spans came in around 5.4 ms with
`maxNodes: 1000` and reduced sample settings; that is an early signal, not the p95 gate above.
