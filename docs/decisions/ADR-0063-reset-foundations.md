# ADR-0063 — Reset: one Model, Structure as a library plugin, a plugin kernel fed by the marketplace

- Status: proposed
- Date: 2026-12-03
- Deciders: Benoit
- Supersedes: ADR-0003, ADR-0033, ADR-0061, ADR-0062 (code graph and classification), ADR-0004 (tags),
  amends ADR-0060 (the marketplace becomes the way to add any plugin). Every other ADR before 0063 moves to `docs/decisions/archive/` and is
  re-confirmed only when a new ADR cites it.

## Context

fluid-coding has about 60k lines of Rust, 33k lines of TypeScript and 62 ADRs. Three code models
coexist and disagree:

1. **fluid's own `CodeGraph`**, built by fluid's language providers (`fluid-core/plugins/language_providers`,
   `fluid-index/graph.rs`) and classified by `matrix_spec.rs` / `.fluid/matrix.json`, with its own
   cell BFS in `fluid-core/impact.rs`.
2. **`badetitou/model` 0.8**, reached by copying `CodeGraph` into a `model_core::Model`
   (`fluid-index/model_bridge.rs`). Model is now at 0.10.1 and ships `model-index`, incremental
   updates and `model-lang-{java,typescript,pharo,rust,python}`.
3. **Structure**, run as a subprocess (ADR-0061). Its JSON has no symbol membership, its version
   probe fails, and ADR-0062 had to keep two classifiers alive while waiting for upstream.

Structure itself keeps its own IR and language frontends (`structure-lang-{java,ts,pharo}`) and
only uses Model for SCIP linking (`structure-core/src/bridge.rs`). Its classifier already produces
membership internally (`Classification.placements`, keyed by top-level symbol); the CLI just does
not emit it.

## Decision

1. **One model: `badetitou/model`.** `model-index` and the `model-lang-*` frontends build and update
   the project's `model_core::Model`. fluid-coding owns no code graph, no language provider and no
   graph algorithm. Analyses run in `model-analysis`.
2. **Structure is a library plugin on that Model.** fluid-coding links a Structure crate and calls
   it in-process on the same `Model`. Matrix cells and graph nodes carry Model entity keys, so
   membership and the impact overlay join without a second classifier. No subprocess, no version
   probe, no temporary JSON file.
3. **A small kernel with five ports.** Everything else is a plugin behind one of them:
   - **Workspace**: projects, repositories, worktrees, files, git.
   - **Analysis**: takes the `Model` (and a change set), returns typed data. Structure (matrix,
     graph) and `model-analysis` (cycles, impact, degrees) are the first two.
   - **Agent**: ACP only (ADR-0054), one generic adapter; a new agent is configuration (a command),
     not code. `fake` stays the test double.
   - **View**: a web renderer bound to a UI slot, reading an analysis result.

   - **Forge**: GitHub, GitLab and later others — accounts, issues, pull/merge requests, checks.

   MCP exposes the Model and the analysis results to agents through the same ports.
4. **The marketplace is how a plugin is added.** An agent (an ACP command), a review tool (an
   analysis plus its view), a forge provider or an MCP tool server is installed from a catalog
   (ADR-0060: plain-file catalog, checksum, `.fluid/plugins/<id>/`), then bound to its port.
   Built-in plugins use the same manifest and the same path; nothing is wired by a special case.
5. **Kept on the new ports:** the task workflow (local tasks, Board, worktrees, agent dock, Changes
   review, merge), forge GitHub/GitLab, session traces and analysis, device pairing, the plugin
   marketplace, the macOS shell and the web shell (themes, tokens, dock).
6. **Removed:** fluid's `CodeGraph` and language providers, `matrix_spec`, `matrix_file`,
   `fluid-core/impact.rs`, `model_bridge` (0.8), the Structure subprocess bridge, tags (`.fluid/tags`),
   teams and team runs, narrative and the in-house LLM layer, the "Fluid
   Agent", Miller columns, `fluid-wasm`, `back_to_now`. A removed feature comes back only through a
   new ADR on the kernel ports.

## Upstream requirements

On **`badetitou/Structure`**, a library API independent of its CLI:

- `classify(&model_core::Model, &RuleSet) -> Classification` with placements keyed by Model entity
  keys, and `matrix(&Model, &Classification) -> Matrix` with cells and aggregated edges.
- Structure-specific facts (annotations, HTTP/GWT ports) either move into the `model-lang-*`
  frontends as Model entities or relations, or become a Structure enricher over the Model. Structure
  stops building its own language IR.
- Released on crates.io (or pinned by git revision) with the same `model-core` version as
  fluid-coding.

On **`badetitou/model`**: none known yet; fluid-coding moves to 0.10.

## Migration

One PR per step, on its own issue.

- **R0 (this ADR):** archive old ADRs, rewrite `docs/architecture.md`, `AGENTS.md` layers and
  `STATUS.md` around the kernel.
- **R1 — delete:** remove the features in decision 6, with their routes, contracts, fixtures and
  pages. The app still builds and the kept workflow still works (no code graph yet).
- **R2 — Model 0.10:** `fluid-index` builds the Model with `model-index`; `/api/model/*` serves it.
- **R3 — Structure library:** once the upstream API exists, the Structure analysis plugin serves the
  matrix and graph views and the impact overlay on Model keys.
- **R4 — ports:** workspace, analysis, agent, view and forge ports in `fluid-core`; the kept features are
  moved behind them one by one.

## Consequences

- One source of truth for code facts; the matrix, the graph, impact and MCP read the same keys.
- Much less code to maintain; the language list is Model's.
- fluid-coding depends on Structure and Model release trains. A breaking change is absorbed in one
  adapter module per library.
- Until R3, the Structure views are gone from the app.

## Open questions

- Does `fluid-core` depend on `model-core` directly (it is pure), or do only `fluid-index` and the
  analysis plugins see it?
- Incremental Model updates on a dirty checkout: is `model-index`'s incremental path fast enough to
  replace the "last clean matrix" question of ADR-0062?
