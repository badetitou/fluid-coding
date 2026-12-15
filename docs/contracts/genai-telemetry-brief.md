# Brief: improve the GenAI telemetry to the OpenTelemetry GenAI conventions

Status: draft for review. Read this before touching `crates/fluid-server/src/telemetry/`,
`crates/fluid-core/src/session_graph/` or the transcript path. It is a brief, not a decision: the
decision is an ADR (see [Next steps](#next-steps)). It extends [ADR-0027](../decisions/ADR-0027-genai-trace-model.md)
and [ADR-0046](../decisions/ADR-0046-analysis-from-transcript.md).

## Goal

Our span model should follow the OpenTelemetry GenAI semantic conventions
(`open-telemetry/semantic-conventions-genai`, status **Development**, pinned in ADR-0027 as a subset),
so that:

1. every provider adapter (Claude Code, Codex, opencode, a future process agent) fills the same
   first-class fields, and the graph reads one model;
2. the **Run timeline** (`apps/web/src/pages/aiReview/runTimeline/`) can show each run with real
   timing, tokens and tool calls, from recorded telemetry or from the transcript;
3. a later move to a standard exporter, or a comparison with another GenAI-instrumented tool, needs
   no rewrite.

Non-goals for this brief: a new UI, an external collector, a native database read (ADR-0027), and
changing the agents' own behaviour.

## What we have today

Verified in the code at this commit.

| Piece | Where | What it holds |
| --- | --- | --- |
| Receiver | `telemetry/otlp/` | Loopback OTLP/HTTP JSON, attributes capped at 64 keys and 256 characters |
| Normaliser | `telemetry/normalize.rs` | Renames opencode spans to `execute_tool` and `chat`; tags MCP calls |
| Claude adapter | `telemetry/claude.rs` | Maps `claude_code.interaction / llm_request / tool / tool.execution` to `invoke_agent / chat / execute_tool` |
| Transcript spans | `fluid-core/src/session_graph/transcript.rs` | Rebuilds spans from a stored chat when no telemetry exists |
| Model | `fluid-core/src/session_graph/model.rs` | `TraceSpan`, `TraceSession`, `SessionTrace`, `TokenUsage`, `SpanAttribute` |
| Settings | `settings/model/general.rs` | `session_tracing` (on), `capture_gen_ai_content` (off) |

Gaps against the conventions:

1. **No first-class agent identity.** `gen_ai.agent.id` and `gen_ai.agent.version` are absent. Only
   `agent_name` exists, and it is not always set.
2. **Model names are attributes only.** `gen_ai.request.model` and `gen_ai.response.model` are read
   from raw attributes, and not stored on the span. The `chat` label depends on the first one.
3. **Token usage is incomplete.** `TokenUsage` has `input`, `output` and `cache_read`. Missing:
   `gen_ai.usage.cache_write.input_tokens`, and `gen_ai.usage.reasoning.output_tokens` where a
   provider reports it. The convention says `input_tokens` already includes cached tokens, so our
   `input` must be checked against that rule.
4. **Transcript spans have no timing.** `ToolActivity` in `fluid-core/src/sessions.rs` has no start or
   end time. Every transcript span gets a synthetic start and a zero duration, so the Run timeline
   says "No timing recorded for this run". This is the largest functional gap.
5. **No tool type, no skill, no finish reason.** `gen_ai.tool.type`, `gen_ai.skill.name`,
   `gen_ai.skill.source.uri`, and `gen_ai.response.finish_reasons` are not captured.
6. **No cost.** The conventions define no cost attribute. Cost must come from tokens and a price
   table, which is domain logic: it belongs in Rust, in `fluid-core`, with a test.
7. **Metrics are not recorded.** The conventions define `gen_ai.client.operation.duration`,
   `gen_ai.client.token.usage` and `gen_ai.invoke_agent.tool_calls`. We record only spans.
8. **Content capture is all or nothing.** `capture_gen_ai_content` turns on prompts and results
   without a distinction per attribute.

## What to add

### 1. Span fields (`TraceSpan`)

Add first-class, optional fields and keep `attributes` for the rest:

- `agent_id`, `agent_version`, `agent_description`: `gen_ai.agent.id`, `gen_ai.agent.version`,
  `gen_ai.agent.description`.
- `request_model`, `response_model`: `gen_ai.request.model`, `gen_ai.response.model`.
- `finish_reasons: Vec<String>`: `gen_ai.response.finish_reasons`.
- `tool_type`: `gen_ai.tool.type` (`function`, `extension`, `datastore`, as the convention gives).
- `skill_name`, `skill_source_uri`: `gen_ai.skill.name`, `gen_ai.skill.source.uri`, for Claude Code
  skills.
- `conversation_id`: already there. It must always be set from `gen_ai.conversation.id`, or from
  `fluid.conversation.id` when the provider sends none.

### 2. Token usage (`TokenUsage`)

Add `cache_write` and `reasoning_output`. Keep `input` equal to the convention's
`gen_ai.usage.input_tokens`, which includes cached input. Add a test per adapter that checks the
sum against a fixture.

### 3. Timing for transcript spans

`ToolActivity` gets optional `started_at` and `ended_at` (Unix milliseconds). Providers that write a
time per record fill them; the transcript reader reads them when present. Keep the rule from
ADR-0046: a span without a recorded time keeps a zero duration and is marked as such. Never invent a
duration. A transcript with no time at all is still a valid run; it shows the "no timing" state.

### 4. Content opt-in, per attribute

Replace the single `capture_gen_ai_content` switch with capture levels, following the convention's
opt-in attributes:

- `none` (default): no content, `contentRef` absent.
- `tool-args`: `gen_ai.tool.call.arguments`.
- `messages`: `gen_ai.input.messages`, `gen_ai.output.messages`, `gen_ai.system_instructions`.
- `results`: `gen_ai.tool.call.result`.

The convention marks these as sensitive. Keep them in the local trace file only, never in an export
or in logs. Keep the 64-key and 256-character caps, and say when a value was cut.

### 5. Cost, as our extension

Compute `fluid.cost.usd` from the model's price table, in `fluid-core`, from `request_model` or
`response_model` and the token fields. Label it as ours: `fluid.` prefix, never `gen_ai.`. A model with
no price gets no cost, not zero.

### 6. Metrics (later, optional)

Record `gen_ai.client.token.usage` (with `gen_ai.token.type`) and `gen_ai.client.operation.duration`
once spans are complete. Not needed for the Run timeline.

### 7. Adapter mapping, written down

Each adapter must have a table in its module doc: provider names on one side, convention names on
the other, and what is dropped. `claude.rs` already does this for Claude Code. Do the same for Codex
and opencode.

## Rules this must follow

- The Rust side owns the model and the mapping (CLAUDE.md rule 1). React reads the result only.
- Any change to `TraceSpan`, `TraceSession` or `SessionTrace` is a contract change (CLAUDE.md
  rule 2): update the Rust structs, `packages/contracts`, the shared fixture in `fixtures/contracts/`,
  and both sides' tests in the same PR.
- Telemetry stays local and gitignored. No export to an external collector.
- Every field is optional for old stored traces. A reader of a trace written before the change must
  still build the graph. Add a test with an old fixture.
- Performance: `build_session_graph` has a budget for 10k spans (docs/quality/performance.md). Add the
  new fields without a per-span allocation in the hot path, and run the bench.
- Attributes are capped (64 keys, 256 characters). Say in the model when a value was cut.

## How to check a change

- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --all -- --check`.
- `cargo bench -p fluid-core --bench` for the session graph, when it exists; otherwise the criterion
  bench named in the budget doc.
- `pnpm contracts:gen` must not drift; `pnpm -r typecheck` and `pnpm test` pass.
- A fixture per adapter: a real export, trimmed and anonymised, with its expected graph. Do not commit
  real prompts or paths.

## Open questions for the owner

1. Do we store `fluid.cost.usd` at all, or show tokens only? Cost needs a price table that goes stale.
2. Is the price table a file in the repo (`.fluid/` or a `fluid-core` constant), and who updates it?
3. Do we pin one convention version, or follow `main` and accept drift? ADR-0027 pins a subset.
4. Which capture level is the default for a user who is not the owner of the machine?

## Next steps

1. Write an ADR that amends ADR-0027 with this brief's decisions: the field list, the opt-in levels,
   and the rule for cost.
2. Split the work into one issue per item (fields, usage, transcript timing, opt-in levels, cost),
   each its own minimal PR (`github-flow`).
3. Start with item 3 (transcript timing): it unblocks the Run timeline, and it has the clearest test.
