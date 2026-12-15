# ADR-0085 — GenAI telemetry follows the OpenTelemetry GenAI conventions

- Status: proposed
- Date: 2026-12-15 (amended after implementation, same day)
- Amends: ADR-0027 (GenAI trace model), ADR-0046 (analysis from transcript)
- Brief: [docs/contracts/genai-telemetry-brief.md](../contracts/genai-telemetry-brief.md)

## Context

ADR-0027 pinned a subset of the OpenTelemetry GenAI semantic conventions (`invoke_agent`, `chat`,
`execute_tool`, `transfer`, `plan`, `exception`) and normalised each provider into one
`TraceSpan`/`TraceSession`/`SessionTrace` model. Since then several things landed:

- Turns record usage, duration and model (#369, #375) and a turn's cost is estimated from a price table
  (#376, `fluid_core::cost`). The price table is built into `fluid-core` and can be overridden by
  `.fluid/prices.json`.
- A tool call records when it was first seen (`ToolActivity.at`, #330).

The brief lists what was missing against the conventions: no first-class agent identity, model
names only as raw attributes, no cache-write or reasoning tokens, no tool type, skill or finish reason,
no timing on transcript-only runs, no cost on a span, no metrics, and one all-or-nothing content switch
(`captureGenAiContent`, a boolean).

## Decision

1. **First-class span fields.** `TraceSpan` gains optional fields for the convention's attributes, and
   `attributes` keeps the rest:
   - `agent_id`, `agent_version`, `agent_description`: `gen_ai.agent.id`, `gen_ai.agent.version`,
     `gen_ai.agent.description`;
   - `request_model`, `response_model`: `gen_ai.request.model`, `gen_ai.response.model`;
   - `finish_reasons: Vec<String>`: `gen_ai.response.finish_reasons`;
   - `tool_type`: `gen_ai.tool.type`;
   - `skill_name`, `skill_source_uri`: `gen_ai.skill.name`, `gen_ai.skill.source.uri`, for Claude Code skills.

   `conversation_id` is always set, in this order: `fluid.conversation.id` from the OTLP resource (fluid
   tags each run with its chat), else the span's `conversation.id` or `gen_ai.conversation.id`, else the
   trace id. The order is deliberate: a provider's own id must not override fluid's chat tag. Every new
   field is optional and absent on traces written before this change.

2. **Token usage.** `TokenUsage` gains `cache_write` (`gen_ai.usage.cache_creation.input_tokens`) and
   `reasoning_output` (`gen_ai.usage.reasoning.output_tokens`, where a provider reports it). Both are zero
   when absent. The OTLP mapping passes `input` through as reported. The rule that `input` includes cached
   input is a test expectation on the OTLP mapping (`input >= cache_read + cache_write`), not a
   normalisation step: no adapter rewrites its counts yet. An adapter whose provider reports cache traffic
   separately must add it into `input` and carry a per-provider fixture; none does today. Adapters that
   do not split cache traffic leave the new fields at zero, never guess.

3. **Timing for tool calls.** `ToolActivity.at` is the call's start (first seen). `ended_at` records the end
   (see below). A transcript tool span takes its start from `at` and its
   duration from `ended_at`, and is tagged `fluid.timing`: `recorded` when both times parse, `no-end` when
   only the start exists (zero duration). Starts never go backwards: they are clamped to the latest real
   start. A call with no `at`, or an unparsable one, keeps the synthetic order and the "no timing" state
   (ADR-0046 stands: never invent a duration).

   `ended_at` is the moment fluid observed the call settle (`ToolFinished` with done or failed). The server
   stamps it after each batch of progress events, with the same clock and granularity as `at`, and a call
   keeps its first end. It is observed, not provider-given: ACP gives no per-call end time. Its error is the
   delay between the provider finishing a call and fluid reading the update, so a short call can read
   slightly long. Sub-agent calls are not stamped, as they have no `at` either. Where a provider reports its
   own timing in telemetry, that timing stays the source (point 7; telemetry spans win in assembly).

4. **Content opt-in per attribute.** The boolean `captureGenAiContent` becomes a set of opt-in levels
   stored as `captureContent`, following the convention's sensitive opt-ins:
   - `tool-args`: `gen_ai.tool.call.arguments`;
   - `messages`: `gen_ai.input.messages`, `gen_ai.output.messages`, `gen_ai.system_instructions`;
   - `results`: `gen_ai.tool.call.result`.

   The default is the empty set: no content, no `contentRef`. The OTLP mapping drops a content attribute
   whose level is off before storage, and sets `contentRef` only when a kept content attribute exists. A
   legacy `captureGenAiContent: true` maps to all three levels and `false` to none; a non-empty
   `captureContent` wins over the legacy key, and the legacy key is never written back. When levels are
   enabled, the spawned Claude Code process gets the matching flags: `OTEL_LOG_USER_PROMPTS` for messages,
   `OTEL_LOG_TOOL_DETAILS` for tool args, `OTEL_LOG_TOOL_CONTENT` for results. Captured content lives only
   in the local trace file, never in an export or a log. The 64-key cap is unchanged. A value over 256
   characters is cut so that the value plus the `…[truncated]` mark totals 256 characters.

5. **Cost is ours, and it is an estimate.** Cost is not an attribute. `TraceSpan` carries an optional
   typed field `cost: Option<Cost>` (`{currency, amount}`, wire key `cost`, omitted when absent). It is
   computed when a trace is served, never at ingestion and never stored: `TraceSpan::estimated_cost` and
   `SessionTrace::with_costs` in `fluid-core`, through the existing `estimate_turn_cost`, from
   `response_model` (else `request_model`) and the span's tokens. A stale incoming value is replaced. A
   model with no price gets no cost, not zero. Turn cost (#376) follows the same rule.

   The price table: the built-in table in `fluid-core` is the default, updated in a PR when a published
   rate changes. `.fluid/prices.json` overrides it per repository without a release. Cache write has no
   rate in the table, so cache-write tokens add nothing; that is documented on `estimated_cost` and tested,
   which makes the estimate a lower bound for spans that wrote cache. The `fluid.` prefix rule still
   applies to any future cost attribute; none is written today.

6. **Metrics are deferred.** `gen_ai.client.token.usage` and `gen_ai.client.operation.duration` are not
   recorded yet. They wait until spans are complete, and need their own ADR amendment before they are
   recorded (#402).

7. **Adapter mapping is written down.** The Claude Code adapter (`telemetry/claude.rs`) and the opencode
   adapter (`telemetry/normalize.rs`, `telemetry/opencode.rs`) each have a mapping table in their module
   doc: provider names on one side, convention names on the other, and what is dropped. There is no Codex
   adapter: Codex exports no GenAI spans in this repository. It is recorded through its run span
   (`agents/run_span.rs`, provider `codex`) and its transcript spans, and `telemetry/mod.rs` says so. A
   Codex table is added when Codex emits spans.

8. **The subset is pinned.** The attribute names in this ADR are the pinned set. Following a newer
   convention version is an ADR amendment, not a silent drift.

## Implementation

| Point | PR | State |
| --- | --- | --- |
| 1 span fields | #403 (closes #396) | done |
| 2 token usage | #406 (closes #397) | fields done; no provider normalises cache traffic yet |
| 3 tool timing | #407 (closes #398), end stamp #411 | done; `ended_at` stamped when fluid observes the call settle |
| 4 capture levels | #408 (closes #399) | done |
| 5 span cost | #409 (closes #400) | done, as the typed `cost` field |
| 7 adapter docs | #410 (closes #401) | Claude Code and opencode done; no Codex adapter |
| 6 metrics | #402 | deferred |

The PRs are stacked: #403 on `main`, then #406 on #403, and so on through #410. Retarget each to `main`
once its parent merges.

## Consequences

- Each provider fills the same first-class fields, so the graph and the Run timeline read one model.
- A later standard exporter, or a comparison with another GenAI-instrumented tool, maps from the same
  fields without a rewrite.
- `TraceSpan`, `TraceSession`, `SessionTrace`, `TokenUsage`, `ToolActivity` and the settings view are
  contract changes (CLAUDE.md rule 2). Each lands in its own PR with the Rust structs, the zod schemas,
  the shared fixtures and both sides' tests. The web types for these are hand-mirrored, so
  `pnpm contracts:gen` does not cover them.
- Old stored traces and turns must still build the graph; each change ships a test with an old fixture.
- `build_session_graph` keeps its 10k-span p95 budget (`docs/quality/performance.md`). The current 10k
  bench measures about 417 ms, against a budget under 20 ms; that gap predates this ADR and is not closed
  by it. New fields are copied in the mapping step, not allocated in the graph hot path.
- Telemetry stays local and gitignored. Nothing is exported to an external collector.

## Answers to the brief's open questions

1. **Store cost?** No. Cost is computed when a trace is served and is not stored (point 5). It appears on
   a span as the typed `cost` field.
2. **Price table location and owner.** The built-in table in `fluid-core`, with a repository override in
   `.fluid/prices.json`. The maintainer updates the built-in table in a PR when a published rate changes.
3. **Pin or follow `main`?** Pin (point 8). The pinned names are the ones in this ADR.
4. **Default capture level for a user who is not the machine's owner?** None (point 4). Content capture is
   opt-in per attribute, and the default is off for everyone.
