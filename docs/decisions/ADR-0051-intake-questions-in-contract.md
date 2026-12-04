# ADR-0051 — Task intake asks questions in the reply contract

- Status: proposed
- Date: 2026-11-30
- Reset note: the Fluid Agent was removed by [ADR-0063](./ADR-0063-reset-foundations.md).
- Deciders: Benoit (to validate)
- Amends: ADR-0035 (task intake chat), ADR-0045 (streamed task intake)
- Relates to: ADR-0044 (agent questions in dock), #111

## Context

ADR-0035 and ADR-0045 made task intake a durable background run shared by Now and the Board's
"Explain with the agent" form. The prompt already asks for at most two short questions, but those
questions are only prose inside `reply`, so both surfaces force the user to type an answer into a
chat field and the choices are buried in text. ADR-0044 added a graphical question card to the dock,
but it is driven by opencode's live `question` tool events: Claude Code, Ollama and the other
providers reached through the Fluid Agent have no such event in an intake run.

The question shape already exists as a pure Rust wire type (`fluid_core::AgentQuestion`, with its
`items`, options, `multiple` and `custom` flags) and as a zod mirror in `packages/contracts`. The
missing link is the intake reply contract.

## Decision

1. **`IntakeReply` gains `questions: Option<Vec<AgentQuestion>>` next to `reply`, `draft` and
   `set`.** The type is the existing `fluid_core::AgentQuestion`, not a provider-specific event and
   not a second question model. `parse_reply` is still the only parser; it normalizes and validates
   questions on the server and the zod mirror validates the same JSON in the web client.
2. **A question turn carries no proposal.** When `questions` is non-empty, `draft` and `set` must be
   null. The prompt asks for at most two short questions per turn, each with 2–5 options, unique
   keys and an explicit `custom` flag when free text is allowed. Bad shapes are typed errors, never
   silently dropped or guessed.
3. **Both intake surfaces render the same contract.** Now and the Board form show each item as
   radio buttons, checkboxes (`multiple`) or a free-text field (`custom`). Submit stays disabled
   until every item is answered. The answer is formatted by one pure function into a truthful user
   turn ("Question header: chosen option"), so the session transcript records what the user picked.
4. **Answers reuse the existing durable run.** The web client appends that user turn to the same
   transcript and posts it to `POST /api/tasks/intake` with its `conversationId`. No new endpoint,
   no new session store and no AgentPort/tool dependency: the follow-up thread in ADR-0045 starts
   the next background run for every provider alike.
5. **ADR-0044 stays as it is.** Provider-native live question events remain dock-only; this decision
   adds a contract-based channel for intake. The two channels never share a state machine.

## Consequences

- A question asked by an intake run is visible and answerable identically with opencode, Claude Code,
  Ollama and any other selected provider, because the answer travels in the prompt transcript.
- Answers are stored only in the existing session transcript; a later turn can see them, but there is
  no separate answer store and no provider form settlement.
- The prompt adds a fourth field to the one-JSON-object contract. Contract drift is caught by the
  shared fixture, Rust parse tests, zod tests and both surfaces' component tests.
- Boolean and numeric question fields, provider-native live question tools in the dock, and setup,
  Teams, Start Work and free chat remain out of scope.
