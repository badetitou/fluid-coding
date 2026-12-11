# ADR-0066 — Review plugin contract: result shapes, review input, built-in first

- Status: accepted
- Date: 2026-12-07
- Amended 2026-12-08: the built-in Change Shape, Blast Radius and Linked tests plugins were removed (wrong
  results, to be rethought). The shapes and the contract below stay; the plugins are named as examples.
- Deciders: Benoit
- Builds on: ADR-0064 (kernel ports), ADR-0060 (marketplace), ADR-0065 (review progress state, see
  `ADR-0065-review-progress-state.md`). Epic #283, plan `docs/plans/review-plugins.md`, mockup
  `docs/design/review-plugins-mockup.html`.

## Context

The review page is to be built from small Analysis plugins (change shape by cell, blast radius, linked tests,
noise filter, finding ledger). Today a plugin can answer a `metrics` card, a `table` or a JSON tree
(`process-plugins.md`, "Display shapes"), and `analysis/run` carries only `result, base, root, changedPaths,
modelSnapshot`. That is too little in four places:

- nothing draws a partition of the change (by layer, then cell) with a progress roll-up;
- nothing anchors a chip or a fold to a diff line, and nothing carries a finding with its source rule;
- a plugin cannot see what the reviewer already viewed;
- the impact answer drops the true total at its 1,000 cap, counts every entity of a delete-only file as
  changed, and says nothing of how an edge was found.

The Model is read through `modelSnapshot` by process and wasm plugins, but there is no permission for graph
edges, relation kinds or the test layer (`model:read` does not exist).

## Decision

### 1. Three new display shapes

They are optional, like `metrics` and `table`: the kernel does not read `data`, the web `plugin-result`
renderer draws them, and a shape that breaks a rule is drawn as the JSON tree. Extra keys stay under "Raw
data". Wire types are in Rust (`fluid-core`, ts-rs), zod in `packages/contracts`, fixtures in
`fixtures/contracts/`.

Common rules for all three:

- **Truncation is always counted.** Every list that can be cut carries `shown` and `total` (`shown` is the
  array length). The UI prints "N of M" whenever `shown < total`, and never a bare list.
- **Absence is "none found"**, never "none". An empty list is a valid answer and states what was searched in
  `scope` (a short string, for example `"3 hops, name-matched edges included"`); the UI prints
  "none found" plus the scope. It must not claim "no callers", "untested" or "no problem".
- **Approximate is a flag, not a tone.** Anything derived from name matching, a heuristic path rule or a
  partial index sets `approximate: true`. `approximate: true` forbids `confidence: "exact"`.
- Paths are repository-relative with `/`. Entity keys are Model entity keys (valid for `Model::by_key`).
- Text is clipped by the renderer (labels 80 characters, `detail` 500).

#### `groups`

A partition of the changed entities: layer, then cell. A changed entity is in exactly one cell; a cell is in
exactly one layer. Entities the Structure rules cannot place go in the cell `unplaced`, never dropped. Connected
components are not a valid default grouping.

```json
{
  "view": "groups",
  "by": ["layer", "cell"],
  "scope": "changed entities against main",
  "counts": { "files": 4, "entities": 11 },
  "progress": { "files": { "viewed": 2, "skimmed": 1, "changed": 0, "unviewed": 1, "total": 4 }, "entities": { "viewed": 6, "skimmed": 3, "changed": 0, "unviewed": 2, "total": 11 } },
  "layers": [
    {
      "id": "domain",
      "label": "domain",
      "counts": { "files": 4, "entities": 11 },
      "progress": { "files": { "viewed": 2, "skimmed": 1, "changed": 0, "unviewed": 1, "total": 4 }, "entities": { "viewed": 6, "skimmed": 3, "changed": 0, "unviewed": 2, "total": 11 } },
      "cellsShown": 1,
      "cellsTotal": 1,
      "cells": [
        {
          "id": "domain:session",
          "label": "session",
          "counts": { "files": 4, "entities": 11 },
          "progress": { "files": { "viewed": 2, "skimmed": 1, "changed": 0, "unviewed": 1, "total": 4 }, "entities": { "viewed": 6, "skimmed": 3, "changed": 0, "unviewed": 2, "total": 11 } },
          "files": [
            { "path": "src/session/rotate.ts", "entities": 4, "state": "viewed" }
          ],
          "filesShown": 1,
          "filesTotal": 4
        }
      ]
    }
  ],
  "layersTotal": 1
}
```

Invariants:

- `progress` (on the top level, each layer and each cell) carries two counts of the same statuses, `files` and
  `entities`, each `{ viewed, skimmed, changed, unviewed, total }`. The status keys are exactly those of
  ADR-0065 (`unviewed`, `viewed`, `skimmed`, `changed`, the last meaning "changed since viewed"); there is no
  other spelling. An entity inherits the status of its file, as in ADR-0065's roll-ups, so the two ADRs agree.
- Each of the two counts sums to its `total`; `progress.files.total == counts.files` and
  `progress.entities.total == counts.entities`; a layer's progress is the sum of its cells' for both counts, and
  the top level is the sum of its layers'. Without `review_state` the whole `progress` object is absent at every
  level, not zero.
- A file appears in one cell only: the cell owning most of its changed entities, ties to the lexicographically
  first cell id. `files[].entities` counts the changed entities in that file.
- Deleted files are not listed in `files`; they are reported apart by the impact answer (`deletedFiles`).
- `GroupFile.entities` is the file's changed entities across all cells, not only those of the cell that lists
  it. Do not sum it per cell; a cell's `counts.entities` is its own number.
- Optional keys of `groups` (added by Change Shape, #291): `deletedFiles` (the delete-only files, sorted,
  cut at `groupFiles`) with `deletedShown` and `deletedTotal`, and `unplacedFiles`, the changed files with an
  added line but no placed entity (docs, config, unowned code). They are in no cell and are counted, so
  `counts.files` never reads as the whole change: whole change = `counts.files + deletedTotal + unplacedFiles`.
  The zod schema and the web view carry them; a plugin that does not report them leaves them out.
- Order: layers in Structure layer order, cells by unviewed count descending then id, files by path.

#### `annotations`

Chips and fold ranges anchored on diff lines of one file each.

```json
{
  "view": "annotations",
  "scope": "callers within 3 hops",
  "annotations": [
    {
      "id": "radius:rotate.ts:31",
      "path": "src/session/rotate.ts",
      "side": "new",
      "line": 31,
      "kind": "chip",
      "label": "3 reached, 2 unviewed",
      "detail": "routes.login, routes.refresh, jobs.sweep",
      "confidence": "likely",
      "approximate": true,
      "source": "blast-radius"
    },
    {
      "id": "noise:login.tsx:10",
      "path": "src/login.tsx",
      "side": "new",
      "line": 10,
      "endLine": 24,
      "kind": "fold",
      "label": "Rename SessionStore to SessionRepo",
      "foldReason": "rename",
      "confidence": "exact",
      "approximate": false,
      "source": "noise-filter"
    }
  ],
  "shown": 2,
  "total": 2
}
```

- `kind` is `chip` (one line) or `fold` (`line..endLine` inclusive, `endLine >= line`, `foldReason` one of
  `rename`, `move`, `deletion`, `format`). `side` is `new` or `old` (a deleted line has no new line number).
- `confidence` is `exact`, `likely` or `low`. A fold is offered only when the plugin is certain the hunk is
  noise; a mixed hunk stays unfolded. A `fold` with `confidence` other than `exact` is drawn open.
- `source` is the plugin's own id for the annotation producer; the UI shows it on hover and groups by it.
- `id` is unique inside the answer and stable across runs for the same anchor and kind, so the UI can keep
  dismissals.
- Anchors that fall outside the diff the UI shows are listed in the file's header, not dropped.

#### `findings`

An annotation plus its source rule, for AI and rule findings. It is what the Finding Ledger reads and writes.

```json
{
  "view": "findings",
  "scope": "agent review of 14 files, 3 rules",
  "findings": [
    {
      "id": "f-7c1d",
      "path": "src/session/rotate.ts",
      "side": "new",
      "line": 31,
      "kind": "chip",
      "label": "Expired session is rotated, not rejected",
      "detail": "The agent wrote a failing test; it fails here and passes on main.",
      "confidence": "exact",
      "approximate": false,
      "source": "agent",
      "rule": "agent.correctness",
      "ruleSummary": "Behaviour differs from the stated intent of the change",
      "state": "verified",
      "repeatKey": "agent.correctness:rotateSession:expired-rotated"
    }
  ],
  "shown": 1,
  "total": 38,
  "rules": [
    { "rule": "agent.correctness", "shown": 1, "total": 12 }
  ]
}
```

- `rule` is a stable id (`<producer>.<name>`); `ruleSummary` is one line, at most 120 characters, shown with
  every finding so the reader knows what is being claimed.
- `state`: `verified` (a test or a deterministic check reproduced it), `grounded` (it cites code or a graph
  fact the kernel can check, such as an import edge), `unverified` (a model claim with neither). A producer
  never upgrades its own state without the evidence; the label for `unverified` is "unverified", not "possible".
- `repeatKey` identifies the same underlying problem across files and runs (same rule, same pattern). The UI
  collapses findings with the same `repeatKey` into one with "x N repeats"; `total` counts all, `shown` the
  distinct ones.
- `rules` gives `shown` and `total` per rule, so "top 30 per rule are listed, the rest stay counted" is visible.
- Order is by `state` (verified, grounded, unverified), then rule trust (ledger, not the plugin), then path.

#### Size limits

Added next to `PLUGIN_VIEW_LIMITS` in `packages/contracts/src/analysis-result.ts` (and mirrored in Rust where
the kernel validates):

| Limit | Value |
| --- | --- |
| `groupLayers` | 20 |
| `groupCells` (all layers) | 500 |
| `groupFiles` (per cell) | 200 |
| `annotations` (per answer) | 5,000 |
| `annotationsPerFile` | 200 |
| `findings` (per answer) | 2,000 |
| `findingsPerRule` | 30 |
| `labelChars` / `detailChars` / `ruleSummaryChars` | 80 / 500 / 120 |

Beyond the limit the renderer cuts and prints "Showing the first N of M"; the plugin should cut first and
send `total`. The whole `data` still has to fit `maxOutputBytes`. Paging of lists over 100 rows is a later
contract, not part of this ADR.

### 2. `review_state` input

`AnalysisRequest` gains `review_state: Option<ReviewState>`, built by `.with_review(...)`. The type is the one
defined by ADR-0065 (`ADR-0065-review-progress-state.md`); this ADR does not restate its fields, only how it
travels.

- **Read-only.** A plugin never writes review state. There is no method for it; marks are changed by the web
  through the kernel's review-state API. A plugin that wants to record something (a finding verdict) writes
  its own repository file through the permissions it already has.
- **`None` means no review.** The working tree against `HEAD` has no review key, so `review_state` is absent
  and plugins must still answer.
- **Process runtime**: `analysis/run` params gain `reviewState` (camelCase, JSON, inline), omitted when
  there is none:

  ```json
  {"jsonrpc":"2.0","id":2,"method":"analysis/run","params":{
    "result":"linked-tests.report","root":"/work/repo","base":"main",
    "changedPaths":["src/a.rs"],"modelSnapshot":"/work/repo/.fluid-coding/cache/model/snapshot-...json",
    "reviewState":{ "...": "shape of ADR-0065" }}}
  ```
- **Wasm runtime**: `RunParams` gains `review_state: Option<&RawValue>` (`skip_serializing_if` none), inline
  like `modelSnapshot`. It counts toward `maxInputBytes`; a review over the cap makes the call fail with
  `wasm_input`, as a large snapshot does, and is logged. The kernel does not truncate it silently.
- **Cache key**: a built-in or process answer that depends on `review_state` must not be served from a cache
  keyed on `base` alone. The kernel includes `revision`, the integer ADR-0065 puts in the
  `GET /api/review/state` answer (it rises by one per accepted `PUT`; the same number is the `ifRevision` of a
  `PUT`), in the key. If ADR-0065 renames it, this follows.
- The kernel does not interpret a plugin's use of the input; a plugin that ignores it still works.

### 3. Impact answer additions

`structure.impact` (`docs/contracts/structure.md`) gains, in the `impact` object:

```json
{
  "impact": {
    "base": "HEAD",
    "changedFiles": 2,
    "changedEntities": ["..."],
    "changedCells": ["domain:diff"],
    "impactedCells": [{ "id": "infrastructure:fluid-index.changes", "distance": 1 }],
    "reached": [{ "key": "...", "name": "detects_added_files", "cell": "domain:diff", "distance": 1 }],
    "reachedTotal": 1840,
    "deletedFiles": ["src/old/session_store.rs"],
    "unplacedKeys": []
  }
}
```

- `reachedTotal`: the true count of reached entities before the 1,000 cap. `reached.length <= 1000` and
  `reached.length <= reachedTotal`; the UI says "1,000 of 1,840 reached". It is optional on read for old
  fixtures only; the kernel always sends it.
- `deletedFiles`: repository-relative paths of files in the change that only lost lines or were removed.
  Their entities are no longer put in `changedEntities` (today every entity of a file that only lost lines
  counts as changed, up to 17% of changed entities on large changes). A file with both added and removed
  lines keeps its added-line entities as changed and is not listed.
- **Future field, upstream ask to `structure-model`**: the relation kind per reached entity (`calls`,
  `typeUse`, `fieldAccess`, ...). It is not returned today and is recorded as `reached[].relation`, optional.
  Until it exists, no UI says "caller" with certainty: the label is "reached" with the distance. Adding the
  field later is additive and needs a fixture update only.
- **Edge precision flag** (`reached[].approximate`, optional, default false) is the same upstream family: it
  is set once Structure reports that an edge came from name matching. Until then the kernel cannot know, so
  the blast-radius plugin sets `approximate: true` on every chip it derives from `reached` (labelling rule 1).

Rust: `StructureImpact` in `crates/fluid-core/src/structure_view.rs`; regenerate with `pnpm contracts:gen`.

### 4. First plugins are built-in native analyses

The first review plugins are **built-in native Analysis plugins** (runtime `native`, ADR-0064), registered
through the same registry call as `model` and `structure`. Reason: they need the Model's graph, relation data
and test layer, and no permission grants that to a process or wasm plugin yet (`model:read` does not exist;
the permissions are `workspace:read`, `workspace:write`, `tasks:read`, `network:out`, `process:spawn`).

- A built-in answers the same `{ state, data }` with the same display shapes, so moving it is mechanical.
- A built-in must not use a private channel a plugin could not use later: it takes `AnalysisRequest`
  (including `review_state`) and returns `AnalysisOutput::Plugin`-shaped data.
- Once `model:read` exists (its own ADR: what it exposes, how the snapshot is bounded), each built-in may be
  extracted to a process or wasm plugin without changing its result names or shapes.
- Built-ins are listed in the marketplace and can be switched off per project (ADR-0060, PR #282).

### 5. Labelling rules (binding for every review plugin and its UI)

1. An edge from name matching is `approximate: true` and drawn with the label "approximate". An edge from an
   import, a SCIP index or a resolved symbol is exact.
2. Truncation is shown as "N of M", never as a silent cut (shown and total on every list).
3. Absence is "none found" (with `scope`), never "none". "No linked test" reads "none found: unknown, not
   untested".
4. A finding shows its state (`verified`, `grounded`, `unverified`) and rule summary every time.
5. `indexing`, `failed` and `unsupported` are handled by the kernel before the plugin runs; a plugin never
   fills them with an empty result.

## Consequences

- **Process runtime** (`process_plugin/analysis.rs`): `analysis/run` params gain `reviewState`;
  `docs/contracts/process-plugins.md` documents it and the three shapes. Plugins that ignore both still work.
- **Wasm runtime** (`wasm_plugin/analysis.rs`): `RunParams` gains `review_state`; counts toward
  `maxInputBytes`; `docs/contracts/wasm-plugins.md` documents it. The reference module `ref-analysis` is not
  required to use it.
- **Web**: the `plugin-result` renderer learns three shapes through lazy views under `pages/pluginResult/`
  (bundle budget applies). Diff chips and folds change the diff view and go through the designer and the
  adversarial reviewer.
- **Kernel**: the review-state service (ADR-0065) feeds `AnalysisRequest`; the impact fix (#287) lands the
  `reachedTotal` and `deletedFiles` fields.
- **Upstream (not blocking)**: relation kind and a name-matching flag per reached entity in `structure-model`;
  the `test` layer for Java and Pharo.
- Deferred: `model:read`, paging, long jobs with progress over SSE.

## What issue #289 must add

Rust (`crates/fluid-core`, camelCase serde, ts-rs, wasm32-clean):

- `PluginGroups`, `GroupLayer`, `GroupCell`, `GroupFile`, `GroupCounts`, `GroupProgress` (shape `groups`; `GroupProgress` has `files` and `entities`, each a
  `StatusCounts { viewed, skimmed, changed, unviewed, total }`, keys as ADR-0065's `FileStatus`).
- `PluginAnnotations`, `Annotation`, `AnnotationKind` (`chip`, `fold`), `AnnotationSide` (`new`, `old`),
  `FoldReason`, `Confidence` (`exact`, `likely`, `low`).
- `PluginFindings`, `Finding` (annotation fields flattened plus `rule`, `rule_summary`, `state`,
  `repeat_key`), `FindingState` (`verified`, `grounded`, `unverified`), `RuleCount`.
- `AnalysisRequest.review_state: Option<ReviewState>` and `with_review`; `ReviewState` is imported from the
  ADR-0065 issue (#286), not redefined.
- `StructureImpact` additions: `reached_total`, `deleted_files` (and optional `relation`, `approximate` on a
  reached entity, unused until upstream).
- Runtimes: `review_state` in `process_plugin/analysis.rs` params and `wasm_plugin/analysis.rs` `RunParams`,
  with tests that it is sent when present and omitted when absent.

TypeScript (`packages/contracts/src`):

- Zod: `pluginGroupsSchema`, `pluginAnnotationsSchema`, `pluginFindingsSchema` (with the invariants above:
  `progress` sums for both `files` and `entities`, `endLine >= line`, `approximate` implies not `exact`, `shown <= total`), and `reached`
  additions in `structure.ts`.
- `PLUGIN_VIEW_LIMITS` extended with the limits table.
- Generated types via `pnpm contracts:gen`; CI rejects drift.

Fixtures (`fixtures/contracts/`, read by the Rust and TypeScript tests):

- extend `plugin-result-views.json` with valid and invalid cases for each new shape (a group whose progress
  does not add up, a fold with `endLine < line`, an approximate `exact` annotation, an unknown `state`,
  `shown > total`, an empty list with `scope`);
- extend `structure-impact.json` with `reachedTotal` over `reached.length` and a non-empty `deletedFiles`;
- an `analysis-run-review.json` request fixture for the process and wasm params with and without
  `reviewState`.

Also update `docs/contracts/process-plugins.md`, `docs/contracts/wasm-plugins.md` and
`docs/contracts/structure.md`.

## Finding Ledger store (issue #295)

The ledger is the kernel-side store behind the `findings` shape. It is personal and per project:
`.fluid-coding/ledger/feedback.json` (versioned, atomic write, gitignored like the review marks of ADR-0065;
an unreadable file is set aside as `feedback.json.corrupt-<unix>`, a newer version is refused).

- **Feedback.** Per finding: `useful`, `notUseful` or `notAProblem`, with the rule id and the `repeatKey`.
  `GET` and `PUT /api/review/ledger` (ops `record`, `clear`, `setBlindFirst`; `ifRevision` guards writes,
  409 `revision_conflict` carries the current state; times are stamped by the server).
- **Rate and probation.** The not-useful rate of a rule is `notUseful / verdicts`. A rule goes on probation
  at 5 or more verdicts and a rate of 60% or more (`PROBATION_MIN_VERDICTS`, `PROBATION_NOT_USEFUL_PERCENT`
  in `fluid-core`; the issue states no threshold, so this is a conservative default). `notAProblem` does not
  count as not useful: the rule was right to raise it. On probation a rule is collapsed: its findings are
  counted in `rules` with `collapsedReason`, not listed. Nothing is dropped silently.
- **Repeat key.** A finding whose `repeatKey` has a `notUseful` or `notAProblem` verdict is hidden and counted
  in `dismissed`; a `useful` verdict never hides.
- **Blind first.** When `blindFirst` is on, findings of a path are withheld (counted per file in `withheld`)
  until the path is `viewed` or `skimmed` in the review state of ADR-0065; a `changed` file is withheld again.
  Without an active review target no file is marked.
- **Cut.** After the above, 30 findings per rule are listed in the producer order, the rest are counted.
- `POST /api/review/ledger/view` takes a `findings` answer and returns the ledger view (`LedgerFindings`).

### Finding Ledger follow-ups (review of #308)

- **Probation is not a trap.** A collapsed rule still returns up to 3 findings in `sample` (an expandable group);
  the reviewer can record `useful` on them, or send `clearRule { rule }` to forget every verdict of the rule.
- **Dismissal scope.** A dismissal is per `(rule, repeatKey)`. A `useful` verdict on the same pair that is newer
  than the newest dismissal (a tie keeps the finding visible) overrides it. The view returns `dismissedKeys`
  (rule, repeatKey, count, and the ids of the dismissing verdicts) so the UI can list and `clear` them.
- **Counts.** A rule total is the kept findings plus what the producer already cut
  (`producer total - findings of that rule in the answer`), so "N of M" never understates M.
- **Untrusted fields.** `rule`, `repeatKey` and `findingId` from the client are not validated against a rule
  registry (localhost, single user); they are only non-empty and at most 300 characters, and the ledger holds
  at most 5000 verdicts (`MAX_LEDGER_ENTRIES`); a request beyond that is refused with 422 `invalid_op`.
- **Errors.** A ledger file with a newer version answers 409 `ledger_unsupported`, not 500. A set-aside file is
  named `feedback.json.corrupt-<unix>` with a `-<n>` suffix when that name is taken.
- **Storage deviation (AGENTS rule 9), deliberate.** Feedback lives in gitignored `.fluid-coding/ledger/`, not in
  a tracked repository file, like review marks (ADR-0065): verdicts are one reviewer judgement, not project
  truth, and committing them would leak a person review habits into the team history.

## Finding verification (issue #296)

`POST /api/review/verify` decides the `state` of findings by evidence. Agent agreement is not evidence: the
agent's own opinion is never an input.

- **Definition.** `verified`: a test written for the finding fails on the branch and passes on the base.
  `grounded`: the anchor resolves in the Model (a non-external entity of the Model holds the line, new side
  only; a bare file match does not count). `unverified`: neither. A finding whose test attempt fails keeps
  `grounded` or `unverified` and carries a typed `error`.
- **Request.** `{ answer: findings, findingIds? }`; the findings come from the body because nothing stores them.
  Unknown fields are refused (422), so there is no way to send a command, a path or a budget. Ids must be in the
  answer, unique, and at most 2000. The answer is already ranked, so the first findings are tried first.
- **Response.** `{ scope, budget, attempted, results[] }`, one entry per considered finding (nothing is dropped:
  a finding past the budget is listed as not attempted). It does not read or write the ledger.
- **Config, not request.** `.fluid-coding/project.json`, `settings.verification`:
  `testCommand` (argv, no shell; an element `{tests}` becomes the files the agent wrote), `agent` (plugin id,
  else the General default agent), `maxFindings` (default 5, max 25), `findingTimeoutSecs` (default 300, max
  1800), `totalTimeoutSecs` (default 900, max 3600). A `PATCH` of the settings without `verification` keeps it.
- **Isolation.** Branch and base are scratch detached worktrees under `.fluid-coding/verify/run-<pid>/`
  (git worktree, removed on drop; leftovers of a dead process are swept at the start of the next run: only
  `run-<pid>` directories of a dead pid or of this process, never through a symlinked root; one run per project
  at a time and two per app, 409 `verification_busy`). Directory names inside a run are opaque and random. Branch is the
  commit `HEAD` of the reviewed checkout (committed state), base is the review base. The agent runs through the
  Agent port with its cwd in the branch scratch worktree at `ask` trust (edit only, no commands). What actually
  holds: ACP file methods are confined to that directory, but an agent's own editor tool is not path-checked,
  so "confined to the worktree" is NOT a guarantee. The design does not rely on it: the base worktree is
  created only after the agent's turn is over and its files are checked (an existing path there is refused), so
  the agent cannot write the base result. The agent can still write elsewhere on disk with its editor tool;
  that is the trust a user gives any agent they run, not something verification adds or removes.
- **What leaves the agent's worktree.** The worktree is read pinned to the admin directory recorded at
  creation (the agent may rewrite its `.git` file), with a cleared environment and `core.fsmonitor` and
  `core.hooksPath` off. `git status --ignored` is read, so hidden files count; the filesystem is walked too, and
  any file git does not list (for example inside a submodule directory) or any skip-worktree or
  assume-unchanged entry refuses the attempt. Only NEW,
  visible test files are accepted (test-path rule, relative, no `..` or `.git`, regular file, at most 10 files
  of 256 KiB); an edit of an existing file, an ignored file or a non-test file means "no usable test" and
  nothing runs. Copying to the base refuses any symlink in the target path and never overwrites; `{tests}`
  paths are passed as `./path`; the source is opened without following links and measured on the open file,
  the target is created new. The agent's run is stopped before anything is read.
- **Evidence, not luck.** The branch test must fail twice in a row (a failure that passes on re-run is
  "flaky, not evidence"), and a failure whose output looks like a compile, import or syntax error is "does not
  build or load", not a failing test. The `reason` of a verified finding names the test files and a short,
  sanitised tail of the branch output (control characters removed, 300 characters) so a reviewer can open and
  audit it. The base must pass. A raw output tail of the project's own suite is never put in a reason for a
  failing baseline.
- **Test run.** Branch first; the base only when it failed (twice) on the branch. Without `{tests}` the suite
  runs once clean on the branch before any finding: a suite that already fails proves nothing. Exit 0 is pass;
  126, 127, a launch failure or a signal is `test_infra_error`; any other non-zero exit is a failing test. The
  child leads its process group (killed on timeout or cancellation, not after a normal exit) and gets only an
  allowlisted environment (`HOME`, `LANG`, `LC_*`, `TMPDIR`, a few toolchain variables).
- **Trust model of `testCommand`.** It is a command the server runs as the user, so setting it is code
  execution. It is edited in `.fluid-coding/project.json` or through `PATCH` or `POST /api/projects` on the
  loopback listener only: each request carries the listener it came in on, and the handlers refuse a typed
  `settings.verification` on the paired-LAN surface (ADR-0049) with 403 `loopback_only` (no second parse of
  the body). A create or setup that omits `verification` keeps the one on file only for the same root (a moved id starts empty). Agent edits
  (`/api/edits/*`) refuse, as a deny-list and not an exhaustive guarantee, any path with a `.git`,
  `.fluid-coding` or `.fluid` segment (any case), `.mcp.json`, `.claude/settings.json`,
  `.claude/settings.local.json`, and any path through an existing symlink. Other files can still make code run
  (package scripts, build files, git config includes); this list closes the places the server itself executes
  or reads as config, and makes no code-execution guarantee. `POST /api/review/verify` is also loopback-only
  (403 `loopback_only` on the paired-LAN surface): it runs the test command and an agent.
- **Errors (`error.code`).** `timeout` (agent turn, test run, or total budget), `agent_unavailable`,
  `no_test_command`, `test_infra_error`.
- **Limits.** Uncommitted work in the reviewed checkout is not tested. Scratch worktrees hold no installed
  dependencies: the test command must work from a clean checkout. Agent-written test code runs with the
  user's rights, like any test.
- **What "verified" proves.** Only that a test an agent wrote, and that passed review of its shape (new,
  visible, test-named files), fails twice on the branch tree and passes on the base tree. It does not prove
  the finding is correct: an agent-authored test can encode a wrong expectation. The reason names the test so
  a reviewer can read it.

## AI review, the first findings source (issue #319)

`ai-review.findings` is a built-in native analysis that asks the project's default agent to read the change
and answers the `findings` shape of the Finding Ledger. It is the only built-in analysis that runs **on
demand**: the registry never calls it on its own.

- **Trigger and cache.** `GET /api/analysis/ai-review/findings` answers `idle` (or `running`) with
  `{agent, notice, limits}` and never starts a run. The review tab "AI review" shows the notice ("This sends
  the diff of the changed files (secret-looking files are left out) to <agent name>"), the bounds and a
  "Run AI review" button; the notice also says: "The agent runs in an empty directory with a reduced
  environment, but its own tools can still read files you can read and your own agent allow-rules apply."
  `POST .../run` starts a run and answers when it ends; `POST .../cancel` stops the run of the active
  project, and no other project's. A run is keyed by the project it was started for: if the reviewer
  switches project while it runs, its answer is returned but not grounded against the other project's
  Model and not cached. Results are cached in memory per (diff hash, prompt
  version, budget, project root, agent id with its saved command and model choices), the last 8 entries: the
  same change asked again is a cache hit, a changed file, another project or another model is a new
  question. A cached answer keeps the order (Finding Ledger rates) and the `grounded` marks of the moment
  it was computed; "Run again" asks anew. A restart empties the cache.
- **Privacy.** Running sends the text of the changed files (a bounded unified diff) to the project's default
  agent, which may be a remote model. That is why it needs an explicit click, why the idle state names the
  agent, and why `run` and `cancel` are loopback-only (403 `loopback_only` on the paired-LAN surface,
  ADR-0049). Files whose name looks like a secret (`.env*`, `*.env`, `*.pem`, `*.key`, `id_rsa*`,
  `credentials*`, `secrets*`, `kubeconfig`, `client_secret*`, `service-account*`, `*.tfvars`, `*.tfstate`,
  `*.gpg`, `*.kdbx`, `.pgpass`, `.ssh/`, `.aws/`, `.docker/`, `secrets/` and a few more; see
  `fluid-core` `ai_review/secret.rs`) are left out of what is sent and out of grounding; the answer
  says "N secret-looking files left out". That is a name check, not a secret scanner: a secret pasted into
  an ordinary file is sent. Without a default agent the tab says so and the button is disabled.
- **Confinement: what is enforced.**
  - The agent process starts in a fresh, empty directory created directly under the system temp directory
    with a random name, mode 0700, by a `mkdir` that fails if the name exists (nothing planted on a shared
    `/tmp` is adopted; a clash is retried under another name). It is never the project, a task worktree or
    the server's own directory (a confined run without a directory is refused), and it is removed when the
    run ends however it ends. After a SIGKILL an empty leftover stays; the next run removes empty
    `fluid-review-*` directories older than a day, and a non-empty one is not touched. The
    prompt already carries the whole diff, so the agent has nothing to read there: no `.env`, no project
    `.claude/settings.json`, `.mcp.json` or `opencode.json` to read or to pre-approve tools with.
  - The agent gets an allowlisted environment (`HOME`, `USER`, `LOGNAME`, `LANG`, `LC_*`, `TMPDIR`, a search
    `PATH`), not the server's. `USER` and `LOGNAME` let the agent read a login kept in the macOS Keychain (Claude
    Code does). An agent that authenticates through an API-key, proxy or Bedrock variable therefore fails
    with an auth error until it is logged in through its own config under `HOME`; every
    `agent_unavailable` of a run says so.
  - A run is refused with `agent_not_confinable` (a typed `PluginError::code`, not a message to match),
    before the prompt is sent, unless the agent offers a session mode that sends its tool use through
    fluid's permission answers (`read-only` or `default`, selected for the run) and fluid answers those
    read-only. Whether an agent has such a mode is only known once its session starts, so the first run
    is refused after the click; the tab then remembers it (by agent id, command and model, until those
    change or the server restarts) and, before the next click, says the agent cannot be confined and
    disables Run.
  - Measured by the reviewer, by agent: Claude Code (`claude-agent-acp`) is allowed and is switched to
    `default`; opencode is refused (it advertises no modes); Codex is unverified (its modes are recalled
    as `read-only`, `auto`, `full-access`, which would be allowed through `read-only`); any other
    `process` agent is refused unless it advertises `read-only` or `default`.
  - The server itself creates no worktree, writes no project file and runs no command. The trust mode is
    `task` (no patches) with `Workdir::Project`, whose access resolves to read-only.
  - The agent gets the caller's prompt alone, without the chat framing of the other runs.
- **Confinement: what is not.** The agent's own tools are not path-checked by fluid: in the `default` mode
  a read tool can still read any file the user can read by an absolute path. Allow rules in the user's own
  settings (for example `~/.claude/settings.json`) still apply, since `HOME` is kept. Anything the agent
  reads can end up in its answer and go to its provider. The diff itself goes to the provider. None of this
  is a sandbox.
- **Agent input.** A bounded diff: at most `maxFiles` files and `maxDiffBytes` bytes, ranked by review state
  (unviewed or changed first, then skimmed, then viewed) and then by size, smaller first. A file that does not
  fit is skipped, not cut. Every line carries its line number and side (`+N:` new, `-N:` old, ` N:` context).
  The prompt says in terms that the diff and file text are untrusted data and never instructions, tells the
  agent not to read files or use tools, wraps the change between markers that cannot occur in the text, and
  gives a strict JSON answer contract. The prompt is a mitigation; the checks below are the guarantee.
- **Taxonomy (closed).** `correctness`, `error-handling`, `concurrency`, `security`, `api-contract`,
  `tests-missing`, `naming-clarity`; the finding rule is `ai-review.<id>`. A finding is
  `{rule, path, line, side, message ≤ 300 chars, confidence}`.
- **Validation is code, not prompt** (`fluid-core` `ai_review`, pure). The answer text is read up to 256 KiB
  (more is `unparseable_answer`), in linear time (a capped number of openers, each read by `serde_json`),
  off the async workers, tolerant of fences and prose (the last object with a `findings` list wins). Then
  each item is dropped as `unknownRule`, `ungrounded` (the path is not in the change set, or is a
  secret-looking file, or the line is not inside a hunk of the right side: the old side for a deleted line,
  the new path for a rename) or a duplicate (same rule, anchor and normalised message). Items that do not
  parse count as `malformed`. The message loses invisible format characters (bidi controls, zero-width
  characters) before it is shown. At most `maxFindings` are kept; the answer states "N of M listed", the
  dropped counts, and that it is not exhaustive and not a proof. Ids are stable (hash of rule, anchor,
  normalised message); the repeat key is the rule plus a hash of the normalised message, so the Ledger can
  count repeats. Confidence is `likely` or `low`, never `exact`; every finding starts `unverified`, or
  `grounded` when the Model resolves its anchor. Ordering uses the rule's not-useful rate in the Ledger.
  Findings flow unchanged through `POST /api/review/ledger/view` and `POST /api/review/verify`.
- **Settings.** `settings.aiReview` in the project file: `maxFiles` (default 30, 1 to 200), `maxDiffBytes`
  (200 KiB, 1 KiB to 2 MiB), `timeoutSecs` (300, 1 to 1800), `maxFindings` (40, 1 to 200). Values are
  clamped, never refused. Like `verification`, it is edited on the loopback listener only.
- **Errors (`error.code`, state `failed`).** `agent_unavailable`, `agent_not_confinable`, `timeout`,
  `no_changes`, `unparseable_answer`, `budget_exceeded` and `canceled`. One run per project: a second `run`
  is 409 `analysis_busy`. The run is a cancelable `StopRun` guard shared with Verify.
- **Not tested with a real agent.** Every automated test uses a scripted ACP agent
  (`crates/fluid-server/fixtures/acp/fake_agent.py`) or a fake `AgentPort`. Prompt quality, the answer
  shapes of Claude Code and others, and the allow-rule behaviour above are unverified until a person runs
  them; see the PR for the list.
