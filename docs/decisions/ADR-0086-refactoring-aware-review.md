# ADR-0086 — Refactoring-aware review: a built-in `refactorings` annotation producer

- Status: proposed
- Date: 2026-12-15
- Deciders: Benoit
- Builds on: ADR-0066 (annotation shapes: `fold`, `chip`), ADR-0065 (review marks, amended by this ADR),
  ADR-0063 (Model through `model-factory`).
- Design source: Model `docs/refactoring-detection.md` (§4 `model.refactor/1`, §8.1 this integration).
  Needs Model >= 0.14.0 (`IncrementalBuild::model_with_overrides`, refactoring detection since 0.13.0).

## Context

ADR-0066 defines `fold` annotations (`foldReason: rename|move|deletion|format`) and a `Confidence` enum, but
nothing produces them. Model 0.13.0 detects refactorings between two models (`model-diff`,
`model-refactor`: ordered steps with `confidence`, `approximate`, evidence, `spans`, a residual); 0.14.0 can
build the base model without a checkout. fluid has one `IncrementalBuild` per checkout (the head); the base
side is only a git diff.

## Decision

### 1. Base model without a checkout

For a review of `base..head`, the server calls
`IncrementalBuild::model_with_overrides(&[(path, Option<bytes>)], progress)` on the head build, with the
changed files' base content (`git show base:path`; `None` for files added on the head side). A moved or renamed file is two
entries: the old path with its base content, and the new path with `None`. The build's own state is untouched and no indexer runs. The head build enables
`BuildOptions::fingerprints`; without them Model cannot tell a pure move from an edit.

`model_refactor` (`Engine` with `model_factory::refactor_profiles()`) then runs on `(base, head)`. Failures
of the base build or of detection are logged and mean "no refactoring annotations", never a failed review.
Overrides Model reports as `unsupported` (Pharo) or SCIP-dropped files lower coverage; the answer says so in
`scope`.

### 2. Producer `refactorings` (built-in Analysis result `refactorings.annotations`, shape `annotations`)

Domain logic stays in Rust (a module of `fluid-index`; the adapter to Model's report is the only code that
knows `model.refactor/1`).

- **`fold`** with `foldReason: rename` or `move`, **only** for hunks entirely inside a `spans` range of an
  `exact` step (`spans` is what Model lists as fully explained by exact steps). A fold that would not be
  `exact` is not emitted (ADR-0066 draws it open, so it adds nothing). A hunk partly inside a span stays
  unfolded.
- **Caller lines.** Model's spans cover the renamed or moved code itself, not the edited call sites in
  callers. A changed line whose old text, with the step's old name replaced by the new one, equals its new
  text may be folded on fluid's side (old and new text are in the diff), for steps of confidence `exact` or
  `likely`; the fold then carries the step's `confidence` and `approximate`, and is emitted only when
  `exact` and not approximate, like any fold. Otherwise it gets a chip.
- **`chip`** per step, anchored on the first changed line of the target: "Moved from `src/a/s.ts`",
  "Renamed from `get`", `detail` listing the evidence (for example "callers retargeted: 2 of 3"). `confidence`
  and `approximate` are copied from the step (`approximate: true` never with `exact`, as in ADR-0066).
- **Counts.** `shown`/`total` come from `steps.shown`/`steps.total`; the UI prints "N of M" when truncated.
  `scope` is Model's `scope` string. An empty answer is "none found" plus scope, never "no refactoring".
- `source` is `refactorings`; ids are `refactorings:<step id>:<path>:<line>`, stable for the same anchor.

### 3. Wording of behaviour preservation

`preserves_behaviour: unknown` renders as **nothing**, never "safe". `true` renders as
"references updated (resolved)", never "safe refactoring". `false` renders as a warning with
`behaviour_reason`. fluid never computes its own verdict.

### 4. Versioning

Model keeps its `schema: "model.refactor/1"` string. The adapter checks it (an unknown major is an error
logged and treated as no annotations) and maps it to fluid's integer `version` convention: wire `version: 1`
for `/1`. Contract types stay ts-rs generated, with fixtures in `fixtures/contracts/`.

## Consequences

- A PR with a file move and a rename shows one fold and one chip instead of two diffs to read.
- Cost: one extra model composition per review (only changed files are parsed) and a detection run; the answer is
  cached per (Model generation, base). Turning fingerprints on also makes the head build slower: a
  benchmark and a budget in `docs/quality/performance.md` are still to be added.
- Tree-sitter-only models make method renames `likely` + `approximate`, so they get a chip but no fold;
  whole-file moves are `exact` and fold. SCIP-backed projects fold more.
- fluid keeps its conventions; Model keeps its `schema` strings; the adapter is the single translation point.
- Review-mark behaviour for moved files: ADR-0065, amended.
