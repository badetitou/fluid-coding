# ADR-0050 — Start work runs the chosen agent team, one member after the other

- Status: proposed
- Date: 2026-11-30
- Deciders: Benoit (to validate)
- Amends: ADR-0029 (Start work in a task worktree), ADR-0047 (every run traced)

## Context

Agent teams are stored per project in `.fluid/teams.json` (#32) and edited on the Teams page (#33,
#42). Start work (ADR-0029) still ran one configured Fluid Agent in the task worktree, and the session
inspector could not say which agents worked on a task (#34).

## Decision

1. **Choosing the team.** `POST /api/tasks/{key}/start` takes `?team=<id>`. Without it the project's
   first team that has members runs; `?team=` (empty) keeps the single Fluid Agent, as does a project
   with no team. An unknown team, or a team with no members, is refused before the worktree is
   created. The choice is pure (`fluid_core::choose_team`). The Tasks board offers the teams in a
   picker next to Start work; Home's Start work and a card dropped on Doing take the default. The
   autowork queue keeps the single agent until it chooses teams itself (#9).
2. **The run record keeps the team.** The conversation of the run (`ChatSession.team`) stores a copy
   of the team as it was when the run started, so a later edit of `.fluid/teams.json` never rewrites
   what a past run was planned with. The session list shows the team's name.
3. **Ordering and handoff.** Members run sequentially, in the team's order, in the same task
   worktree. The first member is the implementer and gets the task handoff. Each next member gets the
   same handoff, its position and role, and the previous member's answer as a summary (cut at 4,000
   characters). A member's own instructions come last. Each member is one turn of the conversation and
   is started through `AgentPort` with its own provider and model (`agents::build_with_model`): the
   Fluid Agent takes the model from the request, a direct CLI gets it in its command, and a provider
   that takes no model refuses the run. There is no private tool loop: each member is a normal agent
   run (AGENTS.md rule 5).
4. **A failure stops the team.** If a member fails, cannot be built or cannot be saved, its turn
   settles with the error, the members after it do not run and the task stays in progress. Only when
   the last member's answer is saved does the task move to In Review.
5. **Observed, not inferred.** Each member's run span (ADR-0047) carries `fluid.team.id` and
   `fluid.team.member`. Session analysis returns `TraceSession.team` (`fluid_core::team_usage`): a
   member ran when a run span with its ids exists, and failed when that span has an error. With
   session tracing off no run span exists, so the team is marked `traced: false` and the inspector
   says "not traced" rather than "not used".

## Consequences

- A task's conversation can now have turns from several providers; `ChatSession.agent` names the
  provider of the latest turn.
- Members do not run in parallel; that is a later decision (out of scope of #34).
- A review comment (`/comment`) still runs the single Fluid Agent in the task worktree.
- `ChatSession`, `ChatSessionSummary`, `TraceSession` and the start response gain optional `team`
  fields; the shared fixtures carry one team each, so both sides test the shape.
