# ADR-0065 — Review progress state: personal file per (project, repo, base, branch), marks tied to a content hash

- Status: accepted
- Date: 2026-12-07
- Deciders: Benoit
- Builds on: ADR-0043 (review target), ADR-0056 (review starts on the task), ADR-0064 (kernel ports).
  Part of epic #283; implemented by #286. The plugin side is ADR-0066.

## Context

A reviewer of a large change loses track of which files they opened. Nothing records it today:

- There is no review id. The review target is one in-memory `{branch, path, base}`
  (`crates/fluid-server/src/review.rs`), reset by a restart (ADR-0043). The `path` is a worktree directory
  under `.fluid-coding/worktrees/` that can be deleted and recreated, so it cannot identify a review.
- Changed files carry no content hash: `parse_unified_diff` drops the `index` blob line
  (`crates/fluid-core/src/diff.rs`). A mark cannot tell whether the file changed after it was made.
- Several review plugins (ADR-0066: linked tests, blast radius, change shape, finding ledger) need the same
  answer, "which of these files has the reviewer read?". Each keeping its own copy would disagree.

Repository files are the source of truth and caches live in `.fluid-coding/` (AGENTS rule 6). Review
progress is neither a project fact nor a cache; the question is which side it falls on.

## Decision

Decided by the user, recorded here:

1. **Personal and gitignored.** State lives at `.fluid-coding/reviews/<key>.json` in the project root
   (`.fluid-coding` is already in `.gitignore`). Progress is the reviewer's own.
2. **Versioned format.** Every file has `"version": 1`, so a shared mode can be added later without
   breaking existing files.
3. **Rejected for now: tracked `.fluid/reviews/`.** It would let a second reviewer resume where the first
   stopped. It also commits one person's reading noise to the repository, produces merge conflicts whenever a
   branch is reviewed concurrently (one file per branch, rewritten on each click), and needs an identity model
   (whose mark is whose) that does not exist. A shared mode, when wanted, is a new ADR that adds a `scope` to
   the format and one file per reviewer.

Decided here:

### Key

`(project, repo, base, branch)`, all four taken from the server's active review target, never from the client:

- `project`: the project id. `repo`: the repo path relative to the project root (`.` for a single repo).
  `base`: the resolved base ref name (e.g. `main`, as resolved by the default-branch logic of #280).
  `branch`: the branch name as given (it may contain `/`).
- File name: `<key>` is the lowercase hex sha256 of the four fields joined by NUL
  (`project\0repo\0base\0branch`). Branch names with `/` or odd characters are then safe on every filesystem and
  the name has a fixed length. The file body repeats the four fields in `key`; a body whose key differs from the
  requested key is treated as corrupt (below). Two worktrees of the same branch share one state, which is wanted.
- The main checkout with no review target has no branch and no state: both routes answer `409 no_review_target`.

### Content hash

**sha256 of the raw bytes of the file in the reviewed checkout**, lowercase hex, computed in `fluid-index`
(I/O) with `sha2`. A file deleted by the change has `hash: null`.

Why not `git hash-object`: checked in this repo, `git hash-object Cargo.toml` gives `c4d9e684…` and
`shasum -a 256 Cargo.toml` gives `f4cbd2df…`. They differ because git hashes `blob <len>\0` followed by the
content, and `hash-object` on a path applies the clean filters (`core.autocrlf`, `.gitattributes`), so the id
depends on the clone's configuration. It also needs a process per file (or a `--stdin-paths` pipe) for files
that are read anyway. Raw sha256 needs no process, is the same on every machine, and matches the bytes the
reviewer sees on disk. The cost: a pure line-ending change reads as "changed", which is conservative.

Each mark also stores `headAtMark`, the branch head commit when it was made, so the UI can later show "delta
since viewed" as `git diff <headAtMark>..HEAD -- <path>` without storing file contents.

### Marks and invalidation

- One mark per path. `kind` is `viewed` or `skimmed`; `skimmed` means "looked, not read" (bulk renames,
  generated files). A later `viewed` replaces it. There is no `unviewed` kind: no mark means unviewed.
- A mark stores the `hash` it was made on, `at` (RFC 3339 UTC) and `headAtMark`.
- **Status of a changed file**, derived on every read and never stored:
  - no mark: `unviewed`;
  - mark hash equals the current hash: `viewed` or `skimmed`;
  - mark hash differs (the file edited, deleted, or restored after deletion): **`changed`**, "changed since
    viewed". The response keeps the mark's original `kind`.
- **A mark is never deleted silently.** A hash change does not touch the stored mark; it reads as `changed`
  until the reviewer re-marks it (which writes a fresh hash) or clears it with an explicit `clear` op. A mark
  whose path left the change set (rebase, revert) is kept and listed under `orphans`. The server never prunes.
  *Amended by ADR-0086:* a mark whose path left the change set is not an orphan when an `exact` `move-file`
  step of the refactoring detection (ADR-0086) moved it to a path that is in the change set and the new
  file's content hash equals the mark's `hash`. The status read then follows the mark to the new path (the
  same `kind`, `markedAt` and `headAtMark`), and the response says so (`movedFrom`). The stored mark is not
  rewritten by a read; the next `PUT` for the new path writes it there. A step of lower confidence, an
  unequal hash (moved and edited: the file reads `unviewed`/`changed` as before) or a missing detection
  leaves the mark an orphan.
- A state file that cannot be read (invalid JSON, key mismatch) is renamed to
  `<key>.json.corrupt-<unix-seconds>` and a warning is logged; state then starts empty and the response carries
  `"recovered": true` so the UI says so. A file with a newer `version` is left untouched and the server answers
  `500 review_state_unsupported`; it is never rewritten.

### Roll-ups

Marks are per file; Structure counts changed entities. The unit of a roll-up is the **changed entity**, which
inherits the status of its file, so roll-ups agree with Change Shape (ADR-0066).

- Computed by the server in Rust (rule 1), not in React. For each `(layer, cell)` of the Structure view: counts
  of changed entities by status (`unviewed`, `viewed`, `skimmed`, `changed`) and a `total`. A layer roll-up is the
  sum of its cells. File-level counts are in `totals`.
- `rollups` is `null` while Structure is not computed (it is not incremental). File statuses and `totals` never
  wait for it.
- Which entities count as changed is whatever the Structure impact reports; fixing delete-only files is #287.

### API

Both routes act on the active review target.

`GET /api/review/state` returns the state with statuses and roll-ups:

```json
{
  "version": 1,
  "key": { "project": "fluid-coding", "repo": ".", "base": "main", "branch": "284-adr-review-progress-state" },
  "revision": 7,
  "recovered": false,
  "totals": { "files": 12, "unviewed": 8, "viewed": 2, "skimmed": 1, "changed": 1 },
  "files": [
    { "path": "docs/decisions/ADR-0065-review-progress-state.md", "status": "viewed", "kind": "viewed",
      "hash": "9b0c…e41", "markedAt": "2026-12-07T09:14:03Z", "headAtMark": "7f3658a…" },
    { "path": "crates/fluid-server/src/review.rs", "status": "changed", "kind": "viewed",
      "hash": "aa31…7c2", "markedAt": "2026-12-07T09:10:40Z", "headAtMark": "be1b041…" },
    { "path": "README.md", "status": "unviewed", "kind": null,
      "hash": "51de…0ab", "markedAt": null, "headAtMark": null }
  ],
  "orphans": [{ "path": "old/name.rs", "kind": "skimmed", "markedAt": "2026-12-06T18:02:11Z" }],
  "rollups": {
    "layers": [{ "layer": "domain", "total": 40, "unviewed": 31, "viewed": 5, "skimmed": 0, "changed": 4 }],
    "cells": [{ "layer": "domain", "cell": "review", "total": 9, "unviewed": 4, "viewed": 5, "skimmed": 0, "changed": 0 }]
  }
}
```

In `files`, `hash` is the file's **current** hash (`null` if deleted). The stored mark hash is not exposed:
`status` already says whether it matches.

`PUT /api/review/state` applies a batch of operations atomically and returns the same body as `GET`:

```json
{
  "ifRevision": 7,
  "ops": [
    { "op": "mark", "path": "crates/fluid-server/src/review.rs", "kind": "viewed" },
    { "op": "mark", "path": "docs/generated.md", "kind": "skimmed" },
    { "op": "clear", "path": "old/name.rs" }
  ]
}
```

- The client never sends a hash or a time. The server hashes the file and stamps `at` and `headAtMark`, so a
  client cannot mark content it did not see.
- `mark` on a path not in the change set: `422 path_not_in_change`. `ifRevision` is optional; when present and
  different from the stored revision the answer is `409 revision_conflict` with the current state in the body.
  `revision` rises by one per accepted `PUT` (a batch is one revision); an empty `ops` list is a no-op that does
  not bump it.
- Errors use the existing `ApiError` shape. Unknown fields are rejected (`deny_unknown_fields`).

### Stored format

`.fluid-coding/reviews/<key>.json`, written with the temp file + `fsync` + rename pattern of `atomic_write`
(`crates/fluid-index/src/task_files.rs`):

```json
{
  "version": 1,
  "key": { "project": "fluid-coding", "repo": ".", "base": "main", "branch": "284-adr-review-progress-state" },
  "revision": 7,
  "marks": {
    "crates/fluid-server/src/review.rs": { "kind": "viewed", "hash": "aa31…", "at": "2026-12-07T09:10:40Z", "headAtMark": "be1b041…" }
  }
}
```

## Contract the implementation (#286) must build

1. `fluid-core` (pure, wasm32): `ReviewKey`, `MarkKind { Viewed, Skimmed }`, `StoredMark`,
   `FileStatus { Unviewed, Viewed, Skimmed, Changed }`, `ReviewStateResponse`, `ReviewStateOp`, the status
   derivation `status(mark, current_hash)` and the roll-up function; serde `camelCase`, ts-rs, unit tests. No
   I/O and no clock: time and hashes are inputs.
2. `fluid-index/src/review_state.rs`: key to file name, read and write with atomic write, corrupt-file recovery,
   refusal of a newer version, sha256 of worktree files with `sha2`, `headAtMark` through the git runner. Tests:
   concurrent writers do not corrupt the file; an edited file reads `changed` and its mark is still in the file;
   a deleted path; a corrupt file is renamed aside; an orphan is kept.
3. `fluid-server/src/routes/review_state.rs`: `GET` and `PUT /api/review/state` as above, key built from the
   active review target, status codes `409 no_review_target`, `409 revision_conflict`, `422 path_not_in_change`,
   `500 review_state_unsupported`; a per-key write lock so two `PUT`s serialize; modules ≤300 lines.
4. `packages/contracts`: generated types and a zod schema for both bodies; fixtures in `fixtures/contracts/`
   covering `viewed`, `skimmed`, `changed`, `unviewed`, an orphan, and `rollups: null`; tested from both sides.
5. A test that pins the hash: sha256 of a known byte string, and that it differs from the `git hash-object` id
   of the same bytes (guards against swapping the two).
6. `docs/contracts/` gets the JSON examples; `STATUS.md` is updated.

## Consequences

- Progress survives restarts and worktree recreation, and stays on one machine for one user. A second reviewer,
  or the same person on another machine, starts empty. This is the cost of the personal choice.
- A rebase changes hashes only for files whose content changed; the other marks stay valid. Marks on files that
  left the change set stay in the file until cleared, so a state file only grows; one small entry per path.
- Hashing reads every changed file on each `GET`; those files are already read for the diff. The cost is not
  measured. If a profile shows it, cache hashes by (path, mtime, size): a later optimisation outside this contract.
- Line-ending-only edits invalidate marks. Accepted; the reviewer re-marks in one batch.
- Renaming a branch loses its state (the key changes). Accepted; the old file stays on disk, unused.
- Plugins read statuses and roll-ups through the analysis input (ADR-0066). None writes marks and none keeps a
  private copy.
- A shared mode needs a new ADR: a `scope` in the format, one file per reviewer, and a merge rule.
