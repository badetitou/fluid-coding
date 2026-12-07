# Review plugins: work plan

Epic: [#283](https://github.com/badetitou/fluid-coding/issues/283). Slices: ADR state #284, ADR contract #285,
review state core #286, impact fixes #287, progress UI #288, result shapes #289, linked tests #290,
change shape #291, noise spike #292, diff annotations #293, blast radius #294, ledger store #295,
ledger verification #296.

Source: the literature review and scale measurements in this session, and the mockup
[`docs/design/review-plugins-mockup.html`](../design/review-plugins-mockup.html). Each item is one issue and one
minimal PR (CLAUDE.md workflow). Paths come from two read-only scouts; verify them when starting an item.

## Decisions to confirm before wave 0

1. **Where review state lives.** Recommended: `.fluid-coding/reviews/<key>.json` (personal, gitignored), with a
   versioned format so a shared mode can follow. The alternative, `.fluid/reviews/` (tracked), would let a second
   reviewer resume, but commits personal noise and risks merge conflicts. The ADR records the choice.
2. **First plugins are built-in native analyses**, like `model` and `structure`, so they can read the Model without a
   new `model:read` permission. They are extracted to process or wasm plugins once that permission exists.
3. **Review state is a kernel service, not a plugin.** Plugins receive it as an input to the analysis call.

## Findings that shape the plan

- There is no review id today: the review target is one in-memory `{branch, path, base}` (`crates/fluid-server/src/review.rs:12-18`).
  The state key is `(project, repo, base, branch)`; the worktree path is not stable.
- There is no content hash per changed file (`parse_unified_diff` drops the blob line, `diff.rs:83`). Use sha256 of the
  worktree file (`sha2` is already in fluid-core) or `git hash-object`, verified by a test.
- Analysis plugins receive only `result, base, root, changedPaths, modelSnapshot` (`analysis.rs:36-54`,
  `process_plugin/analysis.rs:85-93`, `wasm_plugin/analysis.rs:40-50`). Adding `review_state` is a small change.
- Web: `ChangesPage.tsx` is 130 lines with the file list inline; adding Viewed marks pushes it past 150, so extract
  `pages/changes/FileList.tsx` first. `DiffView` renders every line, unvirtualised; chips and folds need it split.
  No react-query, no testing-library, no Playwright; tests are vitest with `renderToStaticMarkup`.
- Structure returns no relation kind, and it is an external library. The test layer is empty for Java and Pharo. Both
  need an upstream change in `badetitou/model` / `structure-model`: tracked as upstream issues, not blocking.
- `changed_keys` marks every entity of a file that only lost lines as changed (up to 17% of changed entities);
  fixable here in `crates/fluid-index/src/structure_impact.rs`.

## Waves

Agent column: model and effort are set explicitly on every launch (team rule). `designer` and
`adversarial-reviewer` handle UI.

### Wave 0 (docs only, parallel)

| # | Issue | Does | Files | Agent |
| --- | --- | --- | --- | --- |
| 0a | ADR-0065 Review progress state | storage, key, content hash, invalidation, roll-ups, API shape | `docs/decisions/ADR-0065-*.md`, `docs/decisions/README.md` | implementer, sonnet, medium |
| 0b | ADR-0066 Review plugin contract | result shapes `groups`, `annotations`, `findings`; `review_state` input to analysis; impact answer fields; built-in-first rule | `docs/decisions/ADR-0066-*.md` | implementer, sonnet, medium |

0a adds the README row for both ADRs to avoid a conflict. Both are reviewed by the user before wave 1.

### Wave 1 (after the ADRs are accepted)

| # | Issue | Does | Files | Depends | Agent |
| --- | --- | --- | --- | --- | --- |
| 1 | Review state core and API | `ReviewMark` types (serde, ts-rs), file store with atomic write and sha256, `GET/PUT /api/review/state`, zod, fixture, tests | `fluid-core`, `fluid-index/src/review_state.rs`, `fluid-server/src/routes/review_state.rs`, `packages/contracts`, `fixtures/contracts` | 0a | implementer, sonnet, medium |
| 2 | Impact fixes | send `reachedTotal`; list delete-only files apart instead of marking all their entities; benchmark impact on a 1,000-file change | `fluid-index/src/structure_impact.rs`, `fluid-core/src/structure_view.rs`, `docs/quality/performance.md` | none | implementer, sonnet, medium |
| 3 | Review Progress UI | Viewed checkbox, counters, `n` next unviewed, 'changed since viewed' markers, 'delta since viewed'; split `FileList`; pure logic in `model.ts` | `apps/web/src/pages/ChangesPage.tsx`, `pages/changes/*` | 1 (mock mode first) | designer, sonnet, medium; then adversarial-reviewer |

1 and 2 run in parallel (different files). 3 starts against the fixture and switches to the live route when 1 merges.

### Wave 2 (contracts, then plugins)

| # | Issue | Does | Depends | Agent |
| --- | --- | --- | --- | --- |
| 4 | Result shapes and review input | `groups`, `annotations`, `findings` in Rust, zod, fixtures, lazy views under `pages/pluginResult/`; `review_state` in `AnalysisRequest` and both plugin runtimes; contract docs | 0b, 1 | implementer, sonnet, medium |
| 5 | Linked tests and unseen code | built-in analysis: forward walk from test entities (own path rule), joined with review marks; table result | 1, 4 | implementer, sonnet, medium |
| 6 | Change Shape by cell | layer › cell tree of changed entities with progress roll-up; no connected-component default | 1, 2, 4 | implementer, sonnet, medium |
| 7 | Noise Filter spike | can per-file Model fragments give old/new entity bodies to detect rename and move without a language provider of our own (AGENTS rule 2)? Writes findings, no feature code | none | scout, haiku, medium |

5 and 6 touch different new modules and can run in parallel after 4. 7 can run any time.

### Wave 3 (UI in the diff, then the ledger)

| # | Issue | Does | Depends | Agent |
| --- | --- | --- | --- | --- |
| 8 | Diff chips and folds | split `DiffView`/`DiffContent`; render `annotations` (chips, folds); virtualise | 4 | designer, sonnet, medium; adversarial-reviewer |
| 9 | Blast Radius chips | callers with 'approximate' label, 'N unviewed', banner with the true total | 2, 4, 8 | implementer, sonnet, medium |
| 10 | Finding Ledger store | per-rule feedback file, not-useful rate, probation, repeat key, blind-first reads review marks | 1, 4 | implementer, sonnet, medium |
| 11 | Finding verification | run the agent's proposed test before promoting a finding | 10 | implementer, sonnet, high |

### Upstream (not blocking)

- `structure-model`: return the relation kind per reached entity.
- `structure-model` or built-in rules: fill the `test` layer for Java and Pharo.
- Edge precision: measure with SCIP on (not measured in this session).

## Done criteria for every item

`cargo test --workspace`, clippy, `pnpm test`, `pnpm -r typecheck`; wasm32 check when `fluid-core` changed;
contracts regenerated with fixtures on both sides; bundle check after `pnpm build`; a dogfood note in the PR; UI items
list the states they did not build.

## Hypotheses to test in dogfood (from the mockup sheets)

Marks and next-unviewed leave fewer changed files never opened; reading cell by cell lowers the share of comments
marked 'not a problem'; blind first keeps reviewer-found issues the same; per-rule probation lowers the dismiss rate.
