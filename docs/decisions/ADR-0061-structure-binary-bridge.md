# ADR-0061 — Structure runs behind a pinned-version subprocess bridge in `fluid-index`

- Status: proposed
- Date: 2026-12-03
- Deciders: Benoit (to validate)
- Relates to: ADR-0003 (code graph), ADR-0033 (single analysis engine), AGENTS.md rules 2 (pure core)
  and 7 (typed errors, no panic)

## Context

Structure already owns the layer × domain matrix, its cells and its aggregated edges. Re-implementing
that classification in `fluid-core` would create a second source of truth, but spawning a process and
writing temporary files cannot live in the pure core either. The adapter belongs in `fluid-index`, the
existing filesystem/process layer (ADR-0033 decision 4).

The `structure` CLI changes with its own releases. A bridge that accepts any version would silently
consume a JSON shape it does not understand. The first link of the integration therefore needs an
explicit, tested contract: a minimum version, typed failures and a bounded run.

## Decision

1. **One adapter.** `crates/fluid-index/src/structure_bridge.rs` exposes `StructureBridge` and
   `analyze_worktree`. The bridge runs the executable named `structure`, found on `PATH` plus the
   usual GUI-launch install directories (Homebrew, `/usr/local/bin`, `~/.cargo/bin`, `~/.local/bin`).
   A caller can also pass an explicit binary path.
2. **Pinned minimum version.** `MINIMUM_STRUCTURE_VERSION` is `0.3.5`, the Structure release whose
   matrix JSON this bridge was written against. The bridge probes `structure --version` when it is
   constructed. An older or unparseable version is refused; a newly released compatible version is
   accepted (semantic-version comparison, not equality).
3. **Analyze in the reviewed worktree.** The child runs
   `structure analyze . -o <tmp>/matrix.json` with its current directory set to the worktree, so
   relative discovery and project rules apply to the reviewed checkout, never to fluid-coding's own
   checkout. The `.` root is required by Structure's CLI.
4. **Bounded and disposable.** A fixed 30 s timeout kills and reaps the child. The matrix and any
   child output live in a unique directory under the system temp directory; an RAII guard removes it
   on success, error and timeout. The version probe has its own 5 s bound.
5. **Typed contract.** `StructureBridgeError::code()` returns snake_case codes, including
   `structure_not_installed` (message carries the `cargo install` command) and
   `structure_unsupported_version`. Spawn, probe, non-zero exit, timeout, unreadable matrix, invalid
   JSON and invalid matrix invariants are distinct variants. Non-zero exits and invalid JSON log the
   truncated stderr/reason with `tracing`; no `unwrap`, `anyhow` or `unsafe` is involved.
6. **Serde matrix in the pure core, validated before use.** `crates/fluid-core/src/structure_matrix.rs`
   models the Structure matrix (`project`, `language`, `layers`, `domains`, `cells`, grouped
   `edges`, `stats`, optional projects/warnings/domain tree); `fluid-index` re-exports the types for
   existing bridge callers. A cell exposes `symbols` (Structure's raw `size`, which the reader also
   accepts) and an optional `files` count for adapters that can attribute files; when every cell has
   `files`, their sum must equal `stats.files`. Validation checks unique layer ids and domains,
   sorted layers/domains/cells, cell ids of the form `layer:domain`, known cell layers/domains,
   positive sizes, every declared domain having a cell, and edge indices that point into `cells`.
   The top-level matrix ignores unknown fields so a later additive Structure release is not
   rejected; nested contract objects use `deny_unknown_fields` so a change there is deliberate.
   TypeScript declarations are generated with `ts-rs` behind the `ts` feature and committed under
   `packages/contracts/src/generated/` (ADR-0034).

## Consequences

- `fluid-core` stays pure; the server can later expose the matrix behind an HTTP contract without
  moving process or filesystem code.
- A missing or old Structure is a visible, typed failure rather than an empty matrix or invented
  counts.
- The bridge requires a `structure` that answers `--version`; a binary that cannot report a version
  fails closed with `structure_version_probe_failed`.
- Out of scope: installing or downloading Structure and replacing the existing `.fluid/matrix.json` path rules.
  The matrix is served by `GET /api/structure/matrix` (issue #237) and cached under the clean `HEAD` commit.
