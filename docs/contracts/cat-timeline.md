# Contract: SessionTrace to the coding-agent-timeline dataset

Decided in [ADR-0086](../decisions/ADR-0086-run-timeline-coding-agent-timeline.md). Target: CAT data
**version 2** (`@evref-bl/coding-agent-timeline` 0.9.0, `docs/data.md` and `docs/data.schema.json` in
that repository). The mapper lives in `fluid-core` (pure, wasm32-clean), is served by the API (`GET /api/session-analysis/timeline`, below) and is
drawn by the viewer (#417). Source model: `fluid-core/src/session_graph/model.rs` (`SessionTrace`,
`TraceSession`, `TraceSpan`, `TokenUsage`) and `fluid-core/src/cost.rs` (`Cost`), with the conventions of
[ADR-0085](../decisions/ADR-0085-genai-telemetry-conventions.md).

## Time and units

- `t0` is the earliest span start over the sessions that have spans, in whole seconds since 1970. Every other
  time is whole seconds after `t0`: `floor((ms - t0*1000) / 1000)`.
- A call's duration is in tenths of a second: `round(duration_ms / 100)`.
- `calls` (and every other time-ordered list) are sorted by start in milliseconds, then by span order, so two
  calls in one second keep their order.
- The data version is `v: 2`. No other field of the root is written beyond those below.

## Mapping

| CAT | From | Rule |
| --- | --- | --- |
| `t0`, `built` | sessions with spans | earliest span start; `built` is optional in CAT and is passed in by the route as an argument (`fluid-core` reads no clock), ISO 8601; absent if not passed |
| `projects` | the workspace | one entry, the project name; every session's `p` is 0 |
| `sessions[]` | `TraceSession` | `id`: `id` kept to `[\w-]` (ASCII), then cut to its first 8 characters (CAT's data schema says so), except a Codex session (`TraceSession.provider == "codex"`), whose UUIDv7 starts with its time and is cut to its last 8 characters; `uid`: whole `id` kept to `[\w-]`, else the sanitised conversation id, which agent-only sessions lack; when a sanitised value is empty, fall back to the session's index in the selection; when `id` collides after the 8-character cut, extend it by the session index so it is unique in the dataset; `title`; `p` 0; `entry`: `TraceSession.agent` (CAT calls it the entrypoint), which for a chat session is the agent plugin id such as `claude-code`, and may be empty for an unknown id; `a`/`b`: min span start and max span end of the session's own spans, from `t0` (not `TraceSession.start_ms`/`end_ms`, which come from the first and last span in assembly order); `cost`: sum of the `cost.amount` of its counted spans (the spans prompt `tk` counts, so run and chat figures are never added twice) when the currency is `USD`, else 0 (costs are rounded to six decimals, a negative or non-finite amount counts as 0, and a sum above 9007199254.740991 USD, the most a JavaScript number holds as whole micro-dollars, is clamped to it, never collapsed to 0); `host`: `codex` when `TraceSession.provider == "codex"` (for a chat session this is the agent id, which equals the provider id only for codex), absent otherwise |
| span to session | `session_id`, `conversation_id` | a span belongs to the session whose `id` or `conversation_id` its `session_id` names, else its `conversation_id` names, else (as the graph does) the session of its root, else the first session; indexes in `sessions[]` count only the kept sessions. A trace with spans but no session is `no_spans` |
| sessions with no span | `TraceSession` | omitted from `sessions[]` (they have no range and would pin `t0` to 1970) |
| `prompts[]` | every parentless span of a session (one turn each) | a prompt root is a run `invoke_agent` (background runs), a transcript `chat` turn (no telemetry, e.g. Codex; the run's start, end, tokens and error are copied onto it), or an orphan provider span (Claude telemetry spans outside every run window, `chat` or `execute_tool`). `s` session; `t`/`e` start/end; `k` 0; `x` empty unless content was captured (ADR-0085 point 4, later); `br` empty; `id` not written (it is optional in CAT); `tk` `[input, output, cache_read, cache_write, requests, reasoning]` summed over the root's own tokens and its `chat` descendants, but never both: when a root `invoke_agent` carries run `tokens` and has a `chat` descendant, only the `chat` spans count, to avoid a double count; a transcript `chat` root counts its own tokens; `input` is each span's input clamped as for requests (below), `requests` counts the `chat` spans with tokens; `m` most used `response_model`, else `request_model`, else empty string (a tie goes to the first name in alphabetical order); `c` summed cost, else 0 (same rounding and bounds as the session `cost`) (transcript-derived `chat` spans have no model and no cost); every token figure (`tk`, `requests`, `agentRequests`) is clamped at 2^53 - 1, the most CAT's JavaScript reads exactly |
| `tools`, `details` | `tool_name` (else the span name); the call's primary argument when captured | strings kept once, in order of first use; `details[0]` is empty. No span carries a primary argument yet, so every call's detail is 0 |
| `kinds` | fixed | CAT's five base kinds: Shell, Files, Agents, Web, Other, each with a CAT colour name. fluid adds none: `plugins` is `{}` |
| `calls` | `execute_tool` spans | 8 ints: start, duration (tenths), kind, session, flags, tool, detail, prompt (or -1) |
| kind of a call | `tool_name`, MCP tag | the tool name, lower-cased and stripped of `_`, `-` and spaces, picks the kind: `bash`, `shell`, `exec_command`, `local_shell` and the like are Shell; `read`, `write`, `edit`, `glob`, `grep`, `apply_patch` and the like are Files; `webfetch`, `websearch`, `fetch` are Web; `task`, `agent`, `subagent` are Agents (mostly unused, see `agents`); the lists follow CAT's own table in `lib/calls.ts` (Evref-BL/coding-agent-timeline), so `write_stdin` and `monitor` are Shell, `view_image` is Files, and `workflow`, `send_message`, `task_stop`, `task_output`, `list_agents`, `send_input`, `resume_agent`, `wait_agent`, `close_agent` are Agents; anything else, and MCP calls, are Other. A call is MCP when it has the `mcp.server` attribute (primary test; covers `mcp__server__tool` and opencode `<server>_<tool>` names, e.g. `pharo_image_list`), or any span whose `tool_name` starts `mcp__` (transcript spans are not normalised and have no such attribute). `tool_type` is only a pass-through of `gen_ai.tool.type` and is not used |
| flags | span | 1 made by a subagent; 2 `error_type` set and not empty; 4 `fluid.timing` is `no-end` (transcript spans only; the attribute is absent elsewhere); 8 never set |
| `agents`, `callAgents` | nested `invoke_agent` spans | an `invoke_agent` below the root is a subagent: `[session, launching call, agent id]`; the agent id is the span id kept to `[A-Za-z0-9_.-]`, cut to 200 characters (CAT's `^[\w.-]{1,200}$`), or `agent-<position>` when nothing is left. The launching call is always -1: fluid never emits an `execute_tool` span for the launcher (transcript path pushes none; the Claude path moves the launcher's id and `tool_call_id` onto the `invoke_agent`). A synthesised call from the `invoke_agent` would be a separate decision. `callAgents[i]` is 0 for the main agent, else k + 1 |
| `requests`, `agentRequests` | `chat` spans with `tokens` | a `chat` span below a subagent (an `invoke_agent` that has a parent) goes to `agentRequests` as `[start, agent, -1, input, output, cache_read, cache_write, cost or null, turn]` (CAT's 9 items; `agent` indexes `agents`, no subagent prompt is written so the prompt is -1, `turn` is the prompt of its root); the others go to `requests` as `[start, session, prompt or -1, input, output, cache_read, cache_write, cost or null]`; `input` is `input - cache_read - cache_write`, clamped at 0 because ADR-0085 says it includes cache traffic; `cost` is `null` when the span has no USD cost (e.g. no model is known), else the span's cost with the session `cost` rounding and bounds (a negative amount is written as 0). A `chat` span without `tokens` has no request row |
| `failClasses`, `fails`, `failPats`, `failMsgs` | `execute_tool` spans with `error_type` | `fails` indexes calls, so only tool spans qualify (a non-empty `error_type`); one class per distinct `error_type` (known values: `tool_error` for transcript tools, plus whatever providers export); pattern is the `error_type` string; message is the `error.message` attribute when present (tool spans, whose provider may carry it), else the `error_type` string. A failed prompt, run or subagent (`run_failed` on an `invoke_agent` or a copied turn root) has no CAT field and is dropped from `fails` (flag 2 is set on calls only) |
| `compactions`, `apiErrors` | not mapped | empty arrays |
| `repos`, `repoProjects`, `commits`, `prs`, `releases` | not mapped | `[]` (CAT requires them) |
| `commitUrls` | not mapped | `{}` (CAT requires it; an object keyed by repo name) |
| `plugins` | not mapped | `{}` |
| `prices` | not mapped | absent |

## Route

`GET /api/session-analysis/timeline?ids=a,b` (`routes/session_timeline.rs`). `ids` follows the sibling
`/session-analysis` route: comma-separated, at most 20, each a valid session id, required; a bad or missing
list is 400. The trace is resolved by the same code as `/session-analysis` and `/session-analysis/trace`
(`resolve_trace`), costs are derived from the price table, and `cat_dataset` maps it with the active
project's name and `built` from the server clock (ISO 8601). Sessions come back in the order of the sorted
ids, as for the siblings, not in the order of the query.

- 200: the dataset, JSON as in `fixtures/contracts/cat-timeline.json` (`expected`).
- 404 with an error body and no `code`: no project is active (the name comes from the active project).
- 422 with `{ "error": "...", "code": "no_spans" | "no_timing" | "out_of_range" }`: a valid request whose
  selection cannot be drawn (the siblings answer 200 with an empty graph, so there is no sibling status to
  copy; 422, not 404, because the sessions exist or the ids are well formed). Never a 500 for these.
- TypeScript: `catDatasetSchema` in `packages/contracts/src/cat-timeline.ts` is hand-written (ADR-0034's
  generation cannot describe the positional rows without weighing `fluid-core` down): it checks `v === 2`
  and the kind of each required root key, and passes the rest through to CAT's own reader (#417). The web
  client is `fetchTimelineDataset(ids)` in `apps/web/src/api/timeline.ts`; it throws
  `TimelineUnavailableError` with the `code` for the three refusals.

## Errors

- A selection with no span: an empty dataset is not served; the route answers `no_spans` and the page shows
  "No spans captured".
- A selection with spans but no session (`trace.sessions` is empty) answers `no_spans` too.
- A span set where no call span has a real time (including one with no call span at all): the route answers `no_timing` (ADR-0046 and ADR-0085
  point 3: never invent a duration). A call span has a real time when it comes from a provider span (real
  times, no `fluid.timing`) or has `fluid.timing = recorded`. Transcript calls re-timed from a run window have
  no attribute and a synthetic start about 1 ms apart: they count as synthetic. `fluid.timing` only ever takes
  `recorded` or `no-end` and only on transcript spans; it is absent, not "synthetic", elsewhere. A `no-end`
  call (start known, duration 0) is not real timing.
- Calls beyond CAT's limits (start within 2^31 - 1 seconds of `t0`, indexes inside their lists) are a typed
  error, never a panic and never a silent drop.

## Validation

- `fixtures/contracts/cat-timeline.json` holds a fixture trace and its expected dataset. The Rust test
  maps the first and compares with the second; the web test (#417) will read the second through CAT's `readData`.
- A vendored copy of CAT's `data.schema.json` (`fixtures/contracts/cat-data.schema.v0.9.0.json`, named with
  its source version) validates the fixture in the Rust tests, through the `jsonschema` crate, a
  dev-dependency of `fluid-core` that is never built for wasm32. An invariant checker in the tests also checks
  every index and group size on every mapped test dataset. An upgrade of the pinned version re-vendors it in the same PR.

## Not covered

Prompt and answer text, compaction and API-error lanes, CAT's git/forge/release lanes, CAT plugins, price
rows, export and report. Each is a separate decision if it is wanted.
