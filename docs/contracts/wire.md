# Wire contracts

Status: accepted, 2026-11-25; updated for the reset, 2026-12-04. Companion to
[architecture.md](../architecture.md) §5. Contracts that have their own page:
[structure.md](./structure.md) (matrix, graph, impact), [process-plugins.md](./process-plugins.md),
[wasm-plugins.md](./wasm-plugins.md), [session-graph.md](./session-graph.md) and
[chat-sessions.md](./chat-sessions.md).

## Ownership

- Rust structs in `crates/fluid-core` are the source of truth for every wire type. They use
  `#[serde(rename_all = "camelCase")]`; TypeScript follows, never the reverse.
- TypeScript types are generated with `ts-rs` into `packages/contracts/src/generated/` and
  re-exported from `packages/contracts/src/index.ts`; run `pnpm contracts:gen` after changing a
  struct. See [ADR-0034](../decisions/ADR-0034-generated-contracts.md). Other modules still mirror
  their structs by hand with zod.
- zod is only for **untrusted boundaries**: agent output, URL state, plugin manifests and plugin results,
  and fixture tests. Do not re-validate a response Rust just produced; that hides drift instead of
  catching it. The fixture tests are the drift alarm.
- A contract change requires, in one PR: a Rust test, a fixture update, regenerated TypeScript, and
  a web typecheck.

## Casing and nullability

Every wire field is camelCase. Enums are lower-camel strings:

| Enum | Values |
| --- | --- |
| `FileStatus` | `added`, `modified`, `deleted`, `renamed` |
| `CheckStatus` | `pass`, `warn`, `fail`, `skip` |
| `RiskLevel` | `low`, `medium`, `high` |
| `IntentSource` | `agent`, `commit`, `user` |
| `AnalysisState` | `indexing`, `ready`, `unsupported`, `failed` |

`head` is `null` for a working tree. `ChangeBrief` always emits it.

## Stable keys

- **Entity key**: the `badetitou/model` entity key (a SCIP-style symbol string). Matrix members and graph
  nodes carry it; never derive it from row order or a display name.
- **Cell id**: `<layer>:<domain>`, produced by Structure.
- **Generation**: an opaque string that changes on any Model rebuild. Cache entries are keyed by
  `(generation, query)`; never reuse an answer across generations.
- **Plugin id**: unique across all six ports (see [ADR-0064](../decisions/ADR-0064-kernel-ports.md)).

## Change Brief

```json
{
  "version": 1,
  "id": "cb-5f2a8c1d9e3b7a40",
  "base": "main",
  "head": null,
  "createdAt": "2026-11-25T11:42:00Z",
  "files": [{ "path": "src/lib.rs", "status": "modified", "additions": 12, "deletions": 13 }],
  "checks": [{ "id": "typecheck", "label": "Typecheck", "status": "pass", "evidence": [] }],
  "risk": { "level": "medium", "factors": [{ "id": "cross-layer", "label": "Cross-layer edge", "weight": 0.6 }] }
}
```

Facts are deterministic; `intent` is an optional enrichment and never replaces evidence.

## File paths

One path form joins the diff, the Model, the review state and the analyses (#311): paths relative to the
ACTIVE repo, the root of the Model and of the review worktree, with `/` separators and no prefix.
`GET /api/changes` follows it (`src/a.ts`, not `app/src/a.ts`), so a chip, a mark or a progress row keyed by
a Model path lands on the same file. Files of the other repos of a multi-repo project are
`<repo key>/<path>` (outside the Model root, so nothing joins them); repos without a local checkout add no
files. `/api/health` `changedFiles` and `WorkspacePort::changed_files` keep the older `<repo key>/<path>`
form: they only count.

## MCP tools

Every advertised tool is in `packages/contracts/src/mcp-tools.ts` (`mcpTools`). A test asserts that the
schema names and the registry have exactly the same names.

| Tool | Input | Output |
| --- | --- | --- |
| `get_diff` | `base?`, `head?`, `path?` | `{ base, head, files[] with hunks, truncated }` |
| `list_tasks` | filters | the normalized task list |
| `get_task` | `key` | one normalized task |
| `task_brief` | `key`, `context?` | the deterministic handoff brief |

Write tools stay absent from MCP. Exposing Model and analysis results to agents is not built yet.

## Fixtures

`fixtures/contracts/*.json` are parsed by `packages/contracts` tests and by `cargo test`. Run:

```bash
pnpm --filter @fluid-coding/contracts test
```

When a fixture fails, first decide which side is wrong. If Rust serializes it, Rust wins and the
fixture/TS follow. Never change Rust to satisfy a hand-written TypeScript shape.

## Tasks

Task types live in `crates/fluid-core/src/tasks/`; `packages/contracts/src/tasks.ts` mirrors them and
`fixtures/contracts/tasks.json` is the drift alarm. See [ADR-0011](../decisions/ADR-0011-task-tracking.md).

Enums: `TaskSource` = `local`, `github`, `gitlab`; `TaskDraftSource` = `auto`, `local`, `github`,
`gitlab` (default `auto`); `TaskStatus` = `todo`, `in_progress`, `in_review`, `done` (snake_case on
the wire; local frontmatter uses `todo`, `in-progress`, `in-review`, `done`).

Stable keys: `local:12`, `github:owner/repo#12`, `gitlab:group/project#7`. They are opaque and
percent-encoded in path segments.

```json
{
  "version": 1,
  "key": "local:12",
  "source": "local",
  "number": 12,
  "title": "Add task tracking to fluid-coding",
  "body": "## Context\nOne board across providers.\n\n## Acceptance criteria\n- [ ] API routes\n\n## Out of scope\nChat editing.",
  "status": "in_progress",
  "parent": "local:4",
  "children": [],
  "labels": ["core", "tasks"],
  "assignees": [],
  "milestone": "M1",
  "branch": "12-add-task-tracking",
  "createdAt": "2026-11-25T10:00:00Z",
  "updatedAt": "2026-11-25T11:30:00Z",
  "links": { "changes": [], "pullRequests": [] }
}
```

`remoteUrl` and `remoteKey` are optional; `links` holds Change Brief ids and pull request URLs. A brief is
derived, not stored:

```json
{
  "key": "local:12",
  "shortId": "#12",
  "title": "Add task tracking to fluid-coding",
  "status": "In Progress",
  "context": "One board across providers.",
  "acceptance": [{ "text": "API routes", "done": false }],
  "outOfScope": "Chat editing.",
  "branch": "12-add-task-tracking",
  "commitFooter": "Refs #12",
  "filesToRead": [],
  "commands": [],
  "rules": []
}
```

Routes under `/api`:

| Route | Notes |
| --- | --- |
| `GET /tasks` | `statuses`, `labels` are comma-separated; also `source`, `milestone`, `parent` (`root` for top-level), `search`, `limit` (default 200), `offset` |
| `POST /tasks` | `source: auto` (default) creates on the connected forge of the active repo, else locally; explicit `local`/`github`/`gitlab` pins the target and reports a typed error when it is unavailable |
| `GET /tasks/providers` | manifests with capability flags; advertisement only, not a live connection |
| `GET`, `PATCH /tasks/{key}` | read or patch a task; status updates remain local-only |
| `GET /tasks/{key}/brief` | `files`, `commands`, `rules` are comma-separated context lists |
| `GET /tasks/{key}/local.md` | `{ "markdown": "..." }` for local tasks only |
| `POST /tasks/intake` | durable follow-up run: `{ messages, conversationId?, currentSet? }` → `{ conversationId, agent }`; the transcript is bounded to 40 messages of 8,000 bytes ending with a user message |
| `GET /tasks/intake/{conversationId}` | settled `{ reply, draft, set, questions }`; pending → 400, failed → 502, unknown id → 404 |

An intake reply is one JSON object parsed only by Rust (`parse_reply`); the zod mirror in
`packages/contracts/src/tasks.ts` validates the same shape in the web client. `questions` is
`null` or an `AgentQuestion[]` (`id`, `items` with `key`, `header`, `question`, `multiple`, `custom`
and 2–5 `options`). At most two cards per turn, at most four items per card, unique ids and keys,
and `draft`/`set` must stay null while questions are open ([ADR-0051](../decisions/ADR-0051-intake-questions-in-contract.md)).
Answers are appended to the same transcript on the next `POST /tasks/intake`; there is no answer
endpoint and no provider tool dependency.

Local Markdown uses `board.py` frontmatter (`id`, `title`, `status`, `parent`, `branch`, `remote`,
`created`, `updated`, `labels`, `assignees`, `milestone`, plus `remote_key`) and a
body with `## Context`, `## Acceptance criteria` checkboxes and `## Out of scope`. Parsing tolerates
unknown keys; serialization emits that shape so the file stays usable by `board.py`.

GitHub/GitLab snapshots are refreshed from the forge on `GET /tasks`; `POST /tasks` with a connected
account creates a real issue there and normalizes the response into the same `Task` shape
([ADR-0023](../decisions/ADR-0023-forge-issue-creation.md)). Tokens never leave the server.

`POST /tasks/{key}/start?files=…&commands=…&rules=…` builds the brief, creates or reuses a git
worktree at `.fluid-coding/worktrees/<sanitized-key>-<fingerprint>/`, and runs the default agent from
General settings with that worktree as its working directory. It returns `{ branch, created, reused, worktree,
conversationId, agent, messages }`; the conversation is also stored under
`.fluid-coding/sessions/`, so the dock can reopen it. Patch proposals from that run are registered
with the edit plugin and apply inside the same worktree, never in the dirty main checkout.

## Edits

`packages/contracts/src/edit.ts` mirrors `fluid_core::plugins::edit`. A `PatchProposal` has an
optional blank `id` (assigned by the server), a `taskKey`, a summary and at least one `FilePatch`. A
file patch uses camelCase `oldStart`/`oldLines`/`newLines` hunks, or an `after` string that replaces
the whole file. Hunk validation is pure and applies bottom-up; whitespace around expected lines is
ignored. A missing file is read as empty so patches can create files. Paths must be relative to
`FLUID_WORKSPACE` and cannot contain `..`.

Routes under `/api`:

| Route | Notes |
| --- | --- |
| `POST /edits/propose` | validates and stores a proposal; assigns `edit-N` when `id` is blank |
| `GET /edits` | lists stored proposals |
| `GET /edits/{id}` | one proposal |
| `POST /edits/{id}/apply` | `{ "trust": "ask" | "auto" }`; `task` is rejected; answers `{ files, repo?, repos }` |

`TrustMode` is `task`, `ask`, `auto` on the wire (ADR-0058); legacy `propose` and `edit` are refused
with a typed error naming the value and the accepted values. Apply validates every patch against its
declared repo before the first write, then writes through a temp sibling plus rename. Proposals are
in-memory until persistence lands.

## Agents and plugins

`packages/contracts/src/agents.ts` mirrors the agent contracts; `plugin-registry.ts` mirrors the registry.
An `AgentRequest` has `taskKey`, `prompt`, `trust` (default `task`), optional `files` and `brief`. An
`AgentResponse` has `agent`, `session`, `patches` and `messages`. Agent output is validated as untrusted
JSON before mapping; process failures become typed plugin errors.

Routes under `/api`:

| Route | Notes |
| --- | --- |
| `GET /plugins` | every manifest by port, with `bound`, `source`, `unboundReason`, plus the refused ones |
| `GET /agents/plugins` | the bound agents: `fake`, `opencode`, `claude-code`, `codex` and installed ones |
| `POST /agents/{id}/run` | one agent turn; unknown id is 404, blank `taskKey` is 400 |
| `GET /analysis/{id}/{result}` | any bound analysis result; a plugin answers `{ state, data }` |
| `GET /review/tabs` | the View plugins of slot `review.tab`, each with `bound`, `renderer`, `binding` |
| `GET /tool-servers` | the MCP servers the next run declares |

## Review progress state

ADR-0065. Both routes act on the active review target; with none they answer `409 no_review_target`. The key
(`project`, `repo`, `base`, `branch`) comes from the server. Fixture: `fixtures/contracts/review-state.json`.
Rust: `fluid-core/src/review_state`; zod: `packages/contracts/src/review-state.ts`.

`GET /api/review/state` answers (abridged; `hash` is the file's current sha256, `null` if deleted):

```json
{ "version": 1, "key": { "project": "fluid-coding", "repo": ".", "base": "main", "branch": "284-adr" },
  "revision": 7, "recovered": false,
  "totals": { "files": 3, "unviewed": 1, "viewed": 1, "skimmed": 0, "changed": 1 },
  "files": [{ "path": "README.md", "status": "unviewed", "kind": null, "hash": "51de…", "markedAt": null, "headAtMark": null }],
  "orphans": [{ "path": "old/name.rs", "kind": "skimmed", "markedAt": "2026-12-06T18:02:11Z" }],
  "rollups": { "layers": [{ "layer": "domain", "total": 40, "unviewed": 31, "viewed": 5, "skimmed": 0, "changed": 4 }],
               "cells": [{ "layer": "domain", "cell": "review", "total": 9, "unviewed": 4, "viewed": 5, "skimmed": 0, "changed": 0 }] } }
```

`rollups` is `null` while Structure has no answer. `PUT /api/review/state` applies a batch atomically and
answers the same body. The client never sends a hash or a time (unknown fields are rejected):

```json
{ "ifRevision": 7, "ops": [{ "op": "mark", "path": "a.rs", "kind": "viewed" }, { "op": "clear", "path": "old/name.rs" }] }
```

Errors: `409 revision_conflict` (body: `error`, `code`, `state` = the current state), `422 path_not_in_change`,
`500 review_state_unsupported` (file written by a newer version, left untouched).

## Tags

Status: proposed ([ADR-0070](../decisions/ADR-0070-tag-manager.md)). Rust: `crates/fluid-core/src/tags/`;
zod: `packages/contracts/src/tags.ts`; shared fixture: `fixtures/contracts/tags.json`.

- `TagRef { tagId, conceptId, origin }` is the type other code reads; `origin` is `own` (manual), `inherited`,
  `rule` or `provided`. `Tag` and `TagConcept` describe the vocabulary; an entity is its Model entity key.
- Stored in `.fluid/tags.json` (`TagDefinitions`): concepts, tags with rules, manual `assignments`,
  `exclusions` and provider switches. Generated and provided tags are never stored.
- Provided tags come from the analysis result `tags.provide`: `{ "provided": [{ "concept", "tag", "entities":
  [key], "conceptName"?, "scope"?, "mode"?, "name"?, "color"?, "pattern"?, "description"? }] }`; ids become
  `<plugin>:<concept>` and `<plugin>:<concept>/<tag>`.
- A plugin opts in to tags with the manifest field `"consumes": ["tags"]`.
- Routes: `GET`/`PUT /api/tags` (a refused save is 422 `tags_invalid` with every `TagError`),
  `POST /api/tags/resolve`, `GET /api/tags/report`, `POST /api/tags/preview`, `POST /api/tags/assignments`,
  `POST /api/tags/adopt`, `GET /api/tags/providers`, `PUT /api/tags/providers/{id}`,
  `POST /api/tags/providers/{id}/recompute`.
## Inspect an entity

ADR-0067. `GET /api/inspect?key=<entity key>` answers what is known about one Model entity (any kind,
containers included). Rust: `InspectResponse` (`fluid-core`, `inspect_view.rs`); zod: `inspectResponseSchema`;
fixture: `fixtures/contracts/inspect.json`.

```json
{ "header": { "key": "…", "name": "rotate", "kind": "function", "container": ["fluid_core", "sessions"],
              "file": "crates/fluid-core/src/sessions.rs", "line": 42 },
  "sections": [{ "id": "edges", "title": "Callers and callees", "source": "model", "state": "ready",
                 "data": { "view": "table", "columns": ["…"], "rows": [], "shown": 0, "total": 0 } }],
  "generation": "model:3" }
```

- Sections follow plugin manifest order. A plugin declares them in its manifest:
  `inspect: { sections: [{ id, title, kinds? }] }` (ids unique per plugin, lowercase, digits, `-`, `_`;
  `kinds` non-empty strings when present; absent means every kind).
- A section is `ready` (with `data`, an ADR-0066 display shape), `failed` or `unsupported` (both with
  `problem: { code, message }` and `data: null`). A section failure never fails the endpoint.
- Errors: `404 entity_not_found` (key not in the Model), `409 model_indexing`, `503 model_failed`. The route
  never waits for a build. Answers are cached by `(generation, key)`.
- Built-in sections: `model/edges` (callers and callees, a capped `table`, 25 rows per direction, `shown` and
  `total` counted) and `structure/placement` (layer, domain, cell as `metrics`; `unsupported` with
  `not_placed` for an entity Structure placed in no cell).
