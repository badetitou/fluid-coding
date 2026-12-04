# ADR-0062 — Structure is the only cell classifier

- Status: proposed
- Date: 2026-12-03
- Deciders: Benoit (to validate)
- Amends: ADR-0033 decisions 1 and 6 (the matrix spec part only). Relates to ADR-0004 (repo files),
  ADR-0061 (Structure bridge), `docs/contracts/structure-matrix.md`, `docs/contracts/wire.md`.

## Context

Two classifiers assign code to the layer × domain cells, and they can disagree:

- **The impact and matrix path** (`/api/impact`, `/api/matrix`, `/api/code-graph`). `fluid-index`
  builds a `MatrixSpec` in `src/matrix_spec.rs`: layers from directory buckets (`src`, `apps`,
  `crates`, …), or from the path rules of `.fluid/matrix.json` (`src/matrix_file.rs`, ADR-0033
  decision 6). `fluid-core` turns it into a `CellIndex` and runs `analyze_impact` on it.
- **The Structure path** (`/api/structure/matrix`, ADR-0061). The `structure` CLI classifies
  symbols into its own layers and domains, configured by `.structure/rules.toml`.

The impact overlay on the Structure graph tab joins on the cell id. It only lines up when one
classifier wins and the other is ignored. Whenever Structure classifies, the impact cells cannot come
from `MatrixSpec`/`CellIndex` without a second source of truth.

Facts observed on 2026-12-03, on this worktree with the installed `structure` binary:

- `structure analyze . --no-scip -o m.json` succeeds in 73 ms with no `rules.toml`. The output keys are
  `project`, `language`, `layers`, `domains`, `cells`, `edges`, `stats`, `domain_tree`. Layers are
  `model` and `unknown`; there are 37 cells. Each cell is `{id, layer, domain, size}`.
- The output carries **no symbol membership**. `size` is a count. Neither `analyze` nor the cell
  edges tell which entity key belongs to which cell, and `build_matrix` needs exactly that to fill
  `symbolKeys`.
- The installed binary rejects `--version` and lists only `analyze` and `impact`. It has no
  `cell_symbols`, which `structure-matrix.md` names as the paginated symbol list. The version probe of
  ADR-0061 decision 2 therefore fails closed: `/api/structure/matrix` answers 422
  `structure_version_probe_failed` on this machine.
- `structure impact` returns a cell-shaped result (`changed_cells`, `impacted_cells`). It is a second
  impact engine. ADR-0033 decision 1 says the Model is the only one, and `badetitou/model`'s
  algorithm is out of scope for #239, so it is not used.

## Decision

1. **Structure is the sole classifier of cells.** A cell id `layer:domain`, its layer and its domain
   come from the Structure matrix and from nothing else. `fluid-core` and `fluid-index` do not derive
   layers or domains from directory buckets, path rules or repo names once this ADR is accepted.
2. **`.fluid/matrix.json` is demoted, then removed.** It is no longer read for classification. While
   the migration runs, a file found in a repo produces one warning per index load: the file is
   ignored, its rules belong in `.structure/rules.toml`. The reader (`matrix_file.rs`) is deleted in
   migration step M4.
3. **`MatrixSpec` and `CellIndex` become an adapter, not a source.** `fluid-index` builds the
   `MatrixSpec` from a Structure matrix plus the membership of step 4, in one adapter with its own
   tests. `fluid-core` keeps `MatrixSpec`/`CellIndex` only as the input shape of `build_matrix` and
   `analyze_impact`. No code in fluid-coding maps a symbol to a cell by its own rules.
4. **Membership comes from Structure.** The join needs, for every classified entity, the cell that
   Structure assigns it. This is an upstream requirement on `badetitou/Structure`: the CLI must emit
   per-cell top-level symbol keys, or a per-symbol cell field, in a form that matches the keys of
   `CodeGraph`. Until it does, `/api/impact` keeps its current classifier. That temporary double source
   is accepted by this ADR and is removed in M4.
5. **Default classification without `.structure/rules.toml`.** Structure's built-in default applies.
   It is the classification `structure analyze` gives a repo with no rules file (observed: `model` and
   `unknown` layers on fluid-coding). fluid-coding adds no default of its own; this ADR documents that
   default in `docs/architecture.md`, and `/api/impact` answers from it rather than failing.
6. **The pinned version follows the membership release.** ADR-0061's minimum version is raised to the
   first Structure release that emits membership and answers `--version`. The probe itself does not
   change; the installed binary is refused until it is upgraded.

## Migration plan

Each step is a separate PR on its own issue. Steps M2 to M4 wait for this ADR to be accepted and for M1.

- **M0 (this ADR):** docs only. `STATUS.md`, `docs/contracts/structure-matrix.md` and
  `docs/contracts/wire.md` state the cell identity source. No wire change.
- **M1 (Structure, upstream):** emit membership; answer `--version`; pin the new minimum in ADR-0061.
- **M2 (fluid-index):** the Structure → `MatrixSpec` adapter. `build_matrix` and `analyze_impact` are fed
  from it. Tests: parity on `fixtures/contracts/impact.json`, and an integration test on the reference
  workspace (fluid-coding itself) where every `/api/impact` cell is one of the Structure matrix cells
  and the set of cells is equal 1:1.
- **M3 (default):** a repo with no `.structure/rules.toml` gets Structure's default. Test: the impact
  answer for such a repo is non-empty and has no warnings about a missing file.
- **M4 (removal):** delete `matrix_spec.rs`, `matrix_file.rs` and the `.fluid/matrix.json` reader; update
  `docs/architecture.md` (`.fluid/matrix.json` no longer in the layout) and ADR-0033 status.
- **M5 (budget):** criterion bench for `analyze_impact` on the Structure-fed spec, recorded in
  `docs/quality/performance.md`, against the impact budget (p95 < 100 ms at 100k LOC).

## Consequences

Positive:

- One classifier. The impact overlay, the Structure tab and the change brief read the same cell ids.
- `.fluid/matrix.json` and its path-rule grammar disappear, so there is less to explain to users.
- The purity rule holds: the adapter lives in `fluid-index`, and `fluid-core` gains no dependency.

Negative and risks:

- **Upstream dependency.** Until Structure emits membership, the temporary double source stays. The
  issue cannot finish in fluid-coding alone.
- **Latency.** Impact would depend on a Structure subprocess (up to 30 s, ADR-0061 decision 4). A clean
  checkout is cached under its `HEAD` commit, but a dirty checkout is analysed on every request, which
  would break the impact budget. Open question for the user: impact for a dirty checkout either uses
  the last clean matrix of the same branch, or returns a typed "analysis pending" state. This ADR
  picks neither; it must be settled before M2.
- Repos that rely on `.fluid/matrix.json` must move their path rules to `.structure/rules.toml` before
  M4 removes the reader. The M2 release note has to say so, because the rules grammar changes with it.

## Alternatives considered

- **Keep both classifiers and join on overlapping ids.** Rejected: the overlay is empty whenever the two
  disagree, which is the case this issue fixes.
- **Derive membership in fluid-core from Structure's `layer:domain` names and file paths.** Rejected: it
  is a second classifier, and it breaks rule 1 of AGENTS.md (domain logic stays in one place).
- **Use `structure impact` for `/api/impact`.** Rejected: a second impact engine, against ADR-0033
  decision 1 and out of scope for #239.
