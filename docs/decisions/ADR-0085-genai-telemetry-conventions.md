# ADR-0085 — GenAI telemetry follows the OpenTelemetry GenAI conventions

- Status: proposed
- Date: 2026-12-15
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

The brief lists what is still missing against the conventions: no first-class agent identity, model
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

   `conversation_id` is always set: from `gen_ai.conversation.id`, else from `fluid.conversation.id`.
   Every new field is optional and absent on traces written before this change.

2. **Token usage.** `TokenUsage` gains `cache_write` (`gen_ai.usage.cache_creation.input_tokens`) and
   `reasoning_output` (`gen_ai.usage.reasoning.output_tokens`, where a provider reports it). `input`
   stays equal to `gen_ai.usage.input_tokens`, which the brief states includes cached input. Each adapter
   must normalise its provider's counts to that rule, with a fixture test that checks the sum. Adapters
   that do not split cache traffic leave the new fields at zero, never guess.

3. **Timing for tool calls.** `ToolActivity.at` is the call's start (first seen). A new optional
   `ended_at` records the end when the provider gives one. A transcript span takes its start from
   `at` and its duration from `ended_at`. A span without a recorded end keeps a zero duration and is
   marked as such (ADR-0046 stands: never invent a duration). A transcript with no time at all is still a
   valid run and shows the "no timing" state.

4. **Content opt-in per attribute.** The boolean `captureGenAiContent` becomes a set of opt-in
   attributes, following the convention's sensitive opt-ins:
   - `tool-args`: `gen_ai.tool.call.arguments`;
   - `messages`: `gen_ai.input.messages`, `gen_ai.output.messages`, `gen_ai.system_instructions`;
   - `results`: `gen_ai.tool.call.result`.

   The default is the empty set: no content, no `contentRef`. A legacy `true` maps to all three, so
   existing users keep what they had. Captured content lives only in the local trace file, never in an
   export or a log. The 64-key and 256-character caps stay, and a value cut by a cap is marked.

5. **Cost is ours, and it is an estimate.** The cost of a turn is computed on the server when a
   conversation is served (#376) and is not stored, so a changed price never rewrites history. A span
   may carry `fluid.cost.usd`, derived in `fluid-core` from `response_model` (else `request_model`) and
   the span's token fields. The `fluid.` prefix marks it as ours, never `gen_ai.`. A model with no price
   gets no cost, not zero.

   Price table: the built-in table in `fluid-core` is the default and is updated in a PR when a published
   rate changes. `.fluid/prices.json` overrides it per repository without a release. Cache write has a
   rate only once the table defines one; until then cache-write tokens are priced at zero and the
   estimate says so.

6. **Metrics are deferred.** `gen_ai.client.token.usage` and `gen_ai.client.operation.duration` are not
   recorded in this ADR's first changes. They wait until spans are complete, and need their own ADR
   amendment before they are recorded.

7. **Adapter mapping is written down.** Every adapter module (`claude.rs`, Codex, opencode) has a table in
   its module doc: provider names on one side, convention names on the other, and what is dropped.

8. **The subset is pinned.** The attribute names in this ADR are the pinned set. Following a newer
   convention version is an ADR amendment, not a silent drift.

## Consequences

- Each provider fills the same first-class fields, so the graph and the Run timeline read one model.
- A later standard exporter, or a comparison with another GenAI-instrumented tool, maps from the same
  fields without a rewrite.
- `TraceSpan`, `TraceSession`, `SessionTrace`, `TokenUsage`, `ToolActivity` and the settings view are
  contract changes (CLAUDE.md rule 2). Each lands in its own PR with the Rust structs, the generated and
  zod types, the shared fixtures and both sides' tests.
- Old stored traces and turns must still build the graph; each change ships a test with an old fixture.
- `build_session_graph` keeps its 10k-span p95 budget (`docs/quality/performance.md`). The new fields are
  copied in the mapping step, never allocated per span in the hot path, and the bench runs with each PR.
- Telemetry stays local and gitignored. Nothing is exported to an external collector.

## Answers to the brief's open questions

1. **Store cost?** No. The estimate is computed when served and not stored (point 5). The span carries
   `fluid.cost.usd` only as a derived view.
2. **Price table location and owner.** The built-in table in `fluid-core`, with a repository override in
   `.fluid/prices.json`. The maintainer updates the built-in table in a PR when a published rate changes.
3. **Pin or follow `main`?** Pin (point 8). The pinned names are the ones in this ADR.
4. **Default capture level for a user who is not the machine's owner?** None (point 4). Content capture is
   opt-in per attribute, and the default is off for everyone.
