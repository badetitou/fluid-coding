# ADR-0051 — Task intake questions travel in the reply contract

- Status: proposed
- Date: 2026-11-30
- Deciders: Benoit (to validate)
- Extends: ADR-0035 (task intake chat), ADR-0045 (streamed task intake)
- Relates to: ADR-0044 (agent questions in the dock)

## Context

ADR-0035 made the intake an agent conversation that proposes an issue draft; ADR-0045 made that
conversation a durable background run whose settled answer is read from
`GET /api/tasks/intake/{conversationId}`. The prompt already asks the agent for short questions, but
today those questions are only prose inside `reply`. Both intake surfaces (Now and the Board form)
therefore have to render them as text and make the user type an answer into the chat field.

ADR-0044 added a graphical question card to the agent dock. It is driven by `AgentEvent::Question`,
which maps opencode's live `question` tool form. That channel only exists for a provider that emits
that event: Claude Code, Ollama and any other provider behind `AgentPort` cannot ask the intake's
questions through it. The intake answer is already a single JSON object parsed by Rust and validated
by a zod mirror, so it is the natural place for a question that every provider can ask.

`fluid_core::AgentQuestion` and its zod mirror `agentQuestionSchema` already describe one question
with items, options, `multiple` and `custom`. Reusing that shape means one UI and one validation
path, not a second intake-only question type.

## Decision

1. **Questions are part of the intake JSON contract.** `IntakeReply` gains
   `questions: Vec<AgentQuestion>` (serde camelCase, empty by default) next to `reply`, `draft` and
   `set`; the TypeScript mirror gains `questions: z.array(agentQuestionSchema).default([])`. Both
   parse the same shared fixture, and no new question struct or schema is introduced.
2. **No provider tool event is involved.** The agent writes the questions into the same JSON object
   it already writes for its reply. The web client reads them from the settled result and sends the
   user's answer as the next user turn of the same intake conversation with its `conversationId`
   (ADR-0045). No `AgentEvent` variant, answer endpoint or provider-specific form settlement is
   added to the intake path.
3. **Existing answers keep their meaning.** A reply without `questions` parses exactly as before:
   serde and zod both default the field to an empty array. A question-only round has `draft: null`
   and `set: null`, and a follow-up round can carry the resulting draft.

## Consequences

- An intake question looks and behaves the same with opencode, Claude Code, Ollama and any other
  `AgentPort` provider, because the answer travels in the prompt transcript rather than in a live
  tool event.
- The settled result is slightly larger. The shared fixture and the Rust and TypeScript tests now
  cover question-only and follow-up answers as well as the older replies without questions.
- Provider-native live questions in the dock stay as ADR-0044 defines them. The two channels share
  the `AgentQuestion` type and UI, but not a state machine; this ADR does not change the dock answer
  route.
- Boolean or numeric question fields, and question cards in setup, Start Work and free chat, remain
  out of scope.
