# Process plugins: JSON-RPC over stdio (Analysis and Forge)

ADR-0064 R4g. An installed plugin of the **Analysis** or **Forge** port can be a `process`: an
executable the kernel starts, talks to over stdio and ends. Agent and Tools processes are not covered
here; they speak ACP and MCP. Wire fixture: `fixtures/contracts/process-plugin.json`. Reference
plugins (Python, standard library only): `crates/fluid-server/fixtures/process/ref_analysis.py` and
`ref_forge.py`. Both sides are tested against the fixture.

An Analysis plugin can also be a WASM module (R4h): the same messages, carried through a module's memory
instead of stdio, with the Model snapshot inline. See [wasm-plugins.md](./wasm-plugins.md). The message
layer (`process_plugin/message.rs`) is shared by the two transports.

## Manifest

An installed `.fluid/plugins/<id>/plugin.json` with `"runtime": "process"` and `kind` `analysis` or
`forge`. `config`:

| Key | Meaning |
| --- | --- |
| `command` | One program. A relative path (`./run.sh`) resolves in the plugin directory and must not contain a `..` component; a bare name is looked up on PATH. |
| `args` | Arguments, strings. |
| `env` | Extra environment, string values. Never a credential: the kernel passes none through env. |
| `timeoutMs` | Per-call limit, default 30000, clamped to 50..600000. |
| `maxOutputBytes` | Cap on all stdout of one call, default 8 MiB, clamped to 1 KiB..64 MiB. |
| `provider` | Forge only, required: `github` or `gitlab`, the accounts the plugin serves. |
| `host` | Forge only, optional: the host whose git remotes the plugin claims (`repository_slug`). |

A bound Forge plugin serves a provider's accounts only when the user picks it: General settings
`forgePlugins` (`{ "github": "<plugin id>" }`) names the plugin per provider, and an unset provider uses
the built-in `forge:<provider>`. Saving a plugin that is not bound or does not declare that provider is a
400 (`invalid_forge_plugin`); a chosen plugin that is later uninstalled is an error at use, never a fallback.

The working directory of every call is the plugin directory. A manifest the kernel cannot run stays
listed with `bound: false` and an `unboundReason` in `GET /api/plugins` (no command, command leaves the
directory, Forge without `provider`, handshake refused, the plugin did not list its results).
`process:spawn` needs the user's consent as for any process plugin (ADR-0013).

## Transport

JSON-RPC 2.0, one JSON object per line, UTF-8, newline-terminated, on stdin (kernel to plugin) and
stdout (plugin to kernel). Stderr is free text for diagnostics. The plugin is **stateless**: the kernel
starts a process per call, sends two requests, reads two responses, closes stdin and kills the process
group. A plugin answers each request in order and may exit after the second answer; it must not rely
on running after it. Ids are numbers: `1` for `initialize`, `2` for the call.

## Handshake

The first request is always `initialize`; nothing else is sent until it is answered correctly.

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"id":"refstats","kind":"analysis"}}
{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"id":"refstats","kind":"analysis"}}
```

The plugin echoes its own `protocolVersion` (1), its manifest `id` and its port `kind`. A mismatch in
any of the three refuses the call with `process_handshake_mismatch`, naming the field. The call's
params, and so the credentials of a Forge call, are sent only after a matching handshake.

## Analysis

`analysis/results`, params `{}`, answers an array of the result names the plugin offers, each
`<id>.<result>` (`refstats.report`). The kernel asks once when it builds the plugin registry (this runs
the process once); a plugin that does not answer stays unbound. These are the names a View binds to.

`analysis/run`:

```json
{"jsonrpc":"2.0","id":2,"method":"analysis/run","params":{
  "result":"refstats.report","root":"/work/repo","base":"main",
  "changedPaths":["src/a.rs"],"modelSnapshot":"/work/repo/.fluid-coding/cache/model/snapshot-...json"}}
{"jsonrpc":"2.0","id":2,"result":{"state":"ready","data":{}}}
```

- `result`: the full name asked for. `root`: the checkout the Model describes. `base`: the review base,
  absent for the working tree against `HEAD`. `changedPaths`: paths relative to `root` the change set
  touches (dirty paths, or the files of `git diff <base>`), sorted.
- `reviewState` (optional): the reviewer's progress on the change, read-only. Absent when no review
  target is active (the working tree against `HEAD`), and a plugin must still answer then. Shape:
  `{ "revision": 3, "totals": { "files": 2, "unviewed": 1, "viewed": 1, "skimmed": 0, "changed": 0 },
  "files": [{ "path": "src/a.rs", "status": "viewed" }] }`, with `status` one of `unviewed`, `viewed`,
  `skimmed`, `changed` (ADR-0065) and one entry per changed path. Marks, hashes and times are not sent;
  a plugin cannot write review state. The kernel keys cached answers on `revision` as well as `base`
  (ADR-0066).
- `modelSnapshot`: path of a file in `model-core`'s own JSON serialization (`{ entities, relations }`,
  see `model-core` `serial.rs`), under `.fluid-coding/cache/model/`. It is written once per Model
  version (atomically: temp file, then rename) and reused by every call on that version; a new version
  writes a new file and removes the old. The plugin only reads it.
- The answer is `{ state, data }`: `state` is `indexing`, `ready`, `unsupported` or `failed`; `data` is
  the plugin's own JSON. While the Model is indexing or failed, the kernel answers the state itself
  (`data` null, or `{ code, message }` when failed) and does not start the plugin.
- Two more states exist for an analysis that runs only when the reviewer asks (`on-demand`, built-in only
  today: `ai-review.findings`, ADR-0066 "AI review"): `idle` (nothing computed yet) and `running` (a run
  is going), both with `data` `{ agent, notice, limits }`. A `process` or `wasm` plugin does not answer
  them: the kernel never starts one on its own request, and `POST .../run` and `POST .../cancel` are
  refused for a plugin that is not on demand (422).

The kernel serves it at `GET /api/analysis/{id}/{result}` as that `{ state, data }` object.

### Entity sections: `analysis/inspect` (optional, ADR-0067)

A plugin that declares `inspect: { sections: [{ id, title, kinds? }] }` in its manifest is asked for those
sections by `GET /api/inspect?key=<entity key>`, one `analysis/inspect` call per section and entity. A
plugin without the field is never asked; a section is asked only for entity kinds in `kinds` (absent: all).

```json
{"jsonrpc":"2.0","id":2,"method":"analysis/inspect","params":{
  "section":"kinds","key":"model rust . . src/`lib.rs`/a().","kind":"function",
  "root":"/work/repo","generation":"model:2","modelSnapshot":"/work/repo/.fluid-coding/cache/model/snapshot-...json"}}
{"jsonrpc":"2.0","id":2,"result":{"state":"ready","data":{"view":"metrics","items":[]}}}
```

- Params: `section` (a declared id), `key` and `kind` (the entity), `root`, `generation` (the Model
  generation the answer must describe) and `modelSnapshot` (the same file as for `analysis/run`; inline in
  the WASM runtime). The kernel does not call while the Model is indexing or failed, nor when the Model
  moved past `generation`: that section is `failed` (`model_not_ready`, `model_failed`, `model_changed`).
- Answer `{ state, data }`: `state` is `ready` (`data` is one of the display shapes below), `failed` or
  `unsupported` (`data` may be `{ code, message }`, which becomes the section's `problem`; default code
  `inspect_failed`). Any other state is `process_bad_result`.
- Same handshake, limits, timeout and error codes as `analysis/run` (see "Limits and errors"). A failure of
  the call (timeout, crash, bad line, JSON-RPC error) is that section's `failed` with the code of the
  table; "method not found" is `unsupported` (`inspect_unsupported`). It never fails the endpoint.

### Display shapes (optional)

`data` is yours. To get a good rendering without shipping code, answer one of these shapes; the web's
`plugin-result` renderer (a View whose `config` is `{ "renderer": "plugin-result", "binding": { "analysis":
"<id>", "result": "<result>" } }`, or just the binding) draws them, and anything else as a JSON tree. The
kernel does not read `data`, so a plugin that ignores this section still works. Extra keys beside the shape
are allowed and stay visible under "Raw data". Wire fixture and edge cases:
`fixtures/contracts/plugin-result-views.json`; zod: `pluginMetricsSchema`, `pluginTableSchema`.

```json
{ "view": "metrics", "items": [ { "label": "Entities", "value": 1240 }, { "label": "Build time", "value": 4.2, "unit": "s" } ] }
{ "view": "table", "columns": ["Path", "Lines"], "rows": [ ["src/a.rs", 120], ["src/b.rs", null] ] }
```

- `metrics`: `items` is an array of `{ label, value, unit? }`; `label` is a non-empty string, `value` a number
  or a string, `unit` a string. Drawn as cards.
- `table`: `columns` is a non-empty array of strings; `rows` an array of rows, each with exactly one cell per
  column; a cell is a string, number, boolean or `null`. Drawn as a scrollable, virtualised table.
- Anything else, and any shape that breaks a rule above (an item with no label, a row of the wrong length, a
  nested cell, an unknown `view`), is drawn as a collapsible JSON tree. Nothing is dropped silently.

#### Review shapes: `groups`, `annotations`, `findings`

ADR-0066. Rust: `PluginGroups`, `PluginAnnotations`, `PluginFindings` (`fluid-core`,
`plugins/result_shapes.rs`); zod: `pluginGroupsSchema`, `pluginAnnotationsSchema`, `pluginFindingsSchema`.
Examples of each, valid and invalid, are in `fixtures/contracts/plugin-result-views.json`. Drawn by lazy views
under `apps/web/src/pages/pluginResult/`. Rules common to all three:

- **Truncation is counted.** A list that can be cut carries `shown` (the array length) and `total`; the page
  prints "N of M" when `shown < total`. `groups` uses `layersTotal`, `cellsShown/cellsTotal`,
  `filesShown/filesTotal`.
- **Absence is "none found"**, with `scope` (what was searched), never "none".
- **Approximate is a flag.** `approximate: true` forbids `confidence: "exact"`.
- Paths are repository-relative with `/`. A label is cut at 80 characters, `detail` at 500, `ruleSummary` at 120.

`groups`: `{ view, by, scope, counts: { files, entities }, progress?, layers: [{ id, label, counts, progress?,
cells: [{ id, label, counts, progress?, files: [{ path, entities, state? }], filesShown, filesTotal }],
cellsShown, cellsTotal }], layersTotal }`. `progress` is `{ files, entities }`, each `{ viewed, skimmed, changed,
unviewed, total }` (exactly these keys, ADR-0065) summing to `total`; `progress.files.total == counts.files`,
`progress.entities.total == counts.entities`; a parent's counts and progress are the sum of its children's when
the children are all listed. `progress` is absent at every level or at none (no review state), never zero.
`groups` may also carry `deletedFiles`, `deletedShown`, `deletedTotal` (files only trimmed or deleted, in no
cell) and `unplacedFiles` (changed files with no placed entity, counted). `files[].entities` is the file's
changed entities across all cells, not the cell's share: never sum it per cell.

`annotations`: `{ view, scope, annotations: [{ id, path, side: "new"|"old", line, endLine?, kind:
"chip"|"fold", label, detail?, foldReason?, confidence: "exact"|"likely"|"low", approximate, source }], shown,
total }`. A fold has `endLine >= line` and a `foldReason` (`rename`, `move`, `deletion`, `format`); a chip has
neither. A fold that is not `exact` is drawn open. `id` is unique in the answer.

`findings`: `{ view, scope, findings: [annotation fields plus rule, ruleSummary, state:
"verified"|"grounded"|"unverified", repeatKey], shown, total, rules: [{ rule, shown, total }] }`. Findings with
one `repeatKey` collapse into one row "x N repeats"; every row shows its `state` and `ruleSummary`.

Limits (`PLUGIN_VIEW_LIMITS`): 20 layers, 500 cells, 200 files per cell, 5,000 annotations (200 per file),
2,000 findings (30 per rule). The `review_state` analysis input (ADR-0066 section 2) is not part of these
shapes; it lands separately.

The renderer bounds what it draws: 100 metric items, 5000 table rows, 30 table columns, a JSON tree 6 levels
deep and 200 entries in all, and text cut at a few hundred characters. What is left out is counted on the page
("Showing the first 5,000 of 12,000 rows"). Keep large answers small anyway: the whole `data` still crosses the
wire, under `maxOutputBytes`.

States: `indexing` shows that the Model is being built and asks again; `failed` shows `data.code` and
`data.message` when the answer carries them (the kernel's own failures do); `unsupported` shows
`data.message` when there is one; `ready` with no data shows an empty message.

## Forge

One method per `ForgePort` operation, params carrying `credentials` (`{ accountId, kind, token,
baseUrl? }`) where the operation needs an account, and the `fluid-core` types otherwise
(`ForgeReviewSummary`, `ForgeReviewDetail`, `LinkedPullRequest`, `Task`, camelCase).

| Method | Params (besides `credentials`) | Result |
| --- | --- | --- |
| `forge/listReviews` | `state?` (`open`, `merged`, `closed`) | `ForgeReviewSummary[]` |
| `forge/getReview` | `id` | `ForgeReviewDetail` |
| `forge/openReviews` | `slug` | `ForgeReviewSummary[]` |
| `forge/createReview` | `slug`, `review { title, body, head, base }` | `{ number, url }` |
| `forge/mergeReview` | `slug`, `number` | anything (ignored) |
| `forge/linkedPullRequests` | `slug`, `task` | `LinkedPullRequest[]` |
| `forge/linkedCheckStates` | `slug`, `tasks` | `{ [taskKey]: ChecksState }` |
| `forge/listIssues` | `slug` | the forge's issues, JSON array |
| `forge/createIssue` | `slug`, `issue { title, body, labels }` | the created issue, JSON |
| `forge/linkSubIssue` | `slug`, `parentNumber`, `childId` | ignored |
| `forge/closeIssue` | `slug`, `number` | ignored |
| `forge/deviceStart` | none, no credentials | `{ deviceCode, userCode, verificationUri, expiresIn, interval }` |
| `forge/devicePoll` | `deviceCode`, no credentials | `{ step: pending }`, `{ step: slowDown, interval? }`, `{ step: denied }`, `{ step: expired }` or `{ step: authorized, identity { label, baseUrl?, username, scopes, token } }` |

`supports(operation)` reads the manifest's `capabilities`: `forge/listReviews`, `forge/getReview`,
`forge/openReviews`, `forge/createReview`, `forge/mergeReview`, `forge/linkedReviews` (both linked
methods), `forge/listIssues`, `forge/createIssue`, `forge/linkSubIssue`, `forge/closeIssue`,
`forge/deviceSignIn` (both device methods). An operation not listed is refused as `Unsupported` before
any process starts; a listed one that the plugin answers with JSON-RPC error `-32601` (method not
found) is refused the same way. `repository_slug` is pure: it matches remotes on `config.host`.
`issue_task` is not offered: a process forge hands issues over as the forge's JSON.

**Credentials** travel in the params of the one call, after the handshake. They are never in argv, in
the environment or in a log. Every string a plugin wrote (stderr, an error message, a line that is not
JSON) is redacted of the call's secrets, raw and JSON-escaped, before it reaches a log or an error.

## Limits and errors

| Code | Cause |
| --- | --- |
| `process_spawn_failed` | the program cannot be started |
| `process_handshake_mismatch` | `protocolVersion`, `id` or `kind` differs |
| `process_timeout` | the whole call exceeded `timeoutMs`; the process is killed |
| `process_output_too_large` | stdout exceeded `maxOutputBytes`; the process is killed |
| `process_protocol_error` | a line that is not JSON, not JSON-RPC 2.0, or a response to another id |
| `process_crashed` | the process ended before it answered (exit status and the tail of stderr) |
| `process_rpc_error` | the plugin answered a JSON-RPC `error` (code and redacted message) |
| `process_bad_result` | the answer does not have the shape the port expects |
| `process_io_error` | talking to the process failed |
| `process_busy` | 8 plugin processes already run and none freed within 5 s; nothing was started |

On every outcome, and when the call is dropped, the kernel kills the plugin's process group and reaps
it: no child is left. On non-unix systems only the direct child is killed, not its descendants. Stderr
is drained, kept up to 64 KiB per call, redacted as a whole and only then cut (1000 characters in logs,
400 in errors), so a secret that straddles the cut never leaks as a prefix. It is logged through
`tracing`: at `warn` when the call failed, at `debug` otherwise. An Analysis failure is a 500 with the
code above; a Forge failure is a `ForgeError::Failed` carrying the redacted message.

## Environment, location and discovery

- **Environment.** The process does not inherit the server's environment: it gets `PATH`, `HOME`,
  `USER`, `LOGNAME`, `LANG`, `LC_*` and `TMPDIR`, plus what the manifest's `config.env` declares.
- **Location.** A relative program or argument path is resolved against the plugin directory and
  canonicalized; a symlink that leaves the directory is refused and the plugin is listed unbound with
  the reason.
- **Discovery.** `analysis/results` is asked once per registry build, in parallel, each under the
  smaller of `timeoutMs` and 5 s; a plugin that misses it is listed unbound with the reason.
- **Snapshot.** The Model file is named for a process-unique revision, read under the index lock. The
  newest 2 of the run are kept (a call on the previous revision may still read it); files of earlier
  runs go once older than 60 s.
- **Change set.** When git cannot report the status of a checkout, the call fails; it does not send an
  empty `changedPaths`.

## Tags

([ADR-0070](../decisions/ADR-0070-tag-manager.md)) Tags are a project service. An Analysis plugin takes part
in two independent ways:

- **Consume.** Declare `"consumes": ["tags"]` in the manifest (next to `permissions`). The Tags page lists
  the plugins that did; a plugin that did not is not offered tags.
- **Provide.** List the result `tags.provide` in `analysis/results` (the full name is `<id>.tags.provide`).
  The kernel calls it on "Recompute" and expects `state: "ready"` and
  `data: { "provided": [{ "concept": "hotspot", "tag": "churn", "entities": ["<Model entity key>"],
  "conceptName"?, "scope"?: ["function"], "mode"?: "multi", "name"?, "color"?, "pattern"?, "description"? }] }`.
  Ids are namespaced by the plugin id, the tags are read-only, and they rank below the user's manual
  assignments and rules. A failed or invalid answer keeps the previous tags and marks the provider failed;
  the plugin's other results are not affected.

## Writing a plugin

Read lines from stdin; for each, answer on stdout and flush. Answer `initialize` first, then the one
method. Unknown methods get `{"error":{"code":-32601,"message":"..."}}`. Keep stdout for protocol
lines only (diagnostics go to stderr). See `ref_analysis.py` and `ref_forge.py`: each is under 170
lines and also scripts the misbehaviours the kernel's tests use (`ref_analysis.py` also scripts one mode per
display shape and state).
