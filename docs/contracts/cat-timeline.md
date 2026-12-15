# Contract: SessionTrace to the coding-agent-timeline dataset

Decided in [ADR-0086](../decisions/ADR-0086-run-timeline-coding-agent-timeline.md). Target: CAT data
**version 2** (`@evref-bl/coding-agent-timeline` 0.9.0, `docs/data.md` and `docs/data.schema.json` in
that repository). The mapper lives in `fluid-core` (pure, wasm32-clean), is served by the API (#416) and is
drawn by the viewer (#417). Source model: `fluid-core/src/session_graph/model.rs` (`SessionTrace`,
`TraceSession`, `TraceSpan`, `TokenUsage`, `Cost`), with the conventions of
[ADR-0085](../decisions/ADR-0085-genai-telemetry-conventions.md).

## Time and units

- `t0` is the earliest `TraceSession.start_ms` of the selection, in whole seconds since 1970. Every other
  time is whole seconds after `t0`: `floor((ms - t0*1000) / 1000)`.
- A call's duration is in tenths of a second: `round(duration_ms / 100)`.
- `calls` are sorted by start, then by span order, so two calls in one second keep their order.
- The data version is `v: 2`. No other field of the root is written beyond those below.

## Mapping

| CAT | From | Rule |
| --- | --- | --- |
| `t0`, `built` | sessions | earliest session start; `built` is the serve time, ISO 8601 |
| `projects` | the workspace | one entry, the project name; every session's `p` is 0 |
| `sessions[]` | `TraceSession` | `id`: first 8 characters of `id` kept to `[\w-]`; `uid`: whole `id` kept to `[\w-]` (else the sanitised conversation id); `title`; `p` 0; `entry`: `agent` (CAT calls it the entrypoint); `a`/`b`: start/end from `t0`; `cost`: sum of its spans' `cost.amount` when the currency is `USD`, else 0; `host`: `codex` for provider `codex`, absent otherwise |
| `prompts[]` | root `invoke_agent` span of a session (one turn each) | `s` session; `t`/`e` start/end; `k` 0; `x` empty unless content was captured (ADR-0085 point 4, later); `br` empty; `tk` `[input, output, cache_read, cache_write, requests, reasoning]` summed over the turn's `chat` spans; `m` most used `response_model`, else `request_model`; `c` summed cost, else 0 |
| `tools`, `details` | `tool_name`; the call's primary argument when captured | strings kept once; `details[0]` is empty |
| `kinds` | fixed | Shell, Files, Agents, Web, MCP, Other, each with a CAT colour name |
| `calls` | `execute_tool` spans | 8 ints: start, duration (tenths), kind, session, flags, tool, detail, prompt (or -1) |
| kind of a call | `tool_name`, `tool_type`, MCP tag | shell tools to Shell; read/write/edit/search to Files; subagent launchers to Agents; fetch/search to Web; `mcp__*` or `tool_type: extension` to MCP; else Other |
| flags | span | 1 made by a subagent; 2 `error_type` set; 4 `fluid.timing` is `no-end`; 8 never set |
| `agents`, `callAgents` | nested `invoke_agent` spans | an `invoke_agent` below the root is a subagent: `[session, launching call or -1, span id]`; `callAgents[i]` is 0 for the main agent, else k + 1 |
| `requests`, `agentRequests` | `chat` spans | `[start, session, prompt or -1, input - cache_read - cache_write, output, cache_read, cache_write, cost or null, ...]`; `input` is clamped at 0 because ADR-0085 says it includes cache traffic |
| `failClasses`, `fails`, `failPats`, `failMsgs` | spans with `error_type` | one class per distinct `error_type`; pattern and message are the `error_type` string (no message is stored) |
| `compactions`, `apiErrors` | not mapped | empty arrays |
| `repos`, `repoProjects`, `commitUrls`, `commits`, `prs`, `releases` | not mapped | empty arrays and `{}` (CAT requires them) |
| `plugins` | not mapped | `{}` |
| `prices` | not mapped | absent |

## Errors

- A selection with no span: an empty dataset is not served; the route answers `no_spans` and the page shows
  "No spans captured".
- A span set where no tool call has recorded timing (every `fluid.timing` is synthetic): the route answers
  `no_timing` (ADR-0046: never invent a duration).
- Calls beyond CAT's limits (start within 2^31 - 1 seconds of `t0`, indexes inside their lists) are a typed
  error, never a panic and never a silent drop.

## Validation

- `fixtures/contracts/cat-timeline.json` holds a fixture trace and its expected dataset. The Rust test
  maps the first and compares with the second; the web test reads the second through CAT's `readData`.
- A vendored copy of CAT's `data.schema.json`, named with its source version, validates the fixture in the
  Rust tests. An upgrade of the pinned version re-vendors it in the same PR.

## Not covered

Prompt and answer text, compaction and API-error lanes, CAT's git/forge/release lanes, CAT plugins, price
rows, export and report. Each is a separate decision if it is wanted.
