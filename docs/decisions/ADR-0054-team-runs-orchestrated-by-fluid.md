# ADR-0054 — Team runs are orchestrated by fluid over ACP and one MCP `delegate` tool

- Status: proposed
- Date: 2026-11-30
- Deciders: Benoit (to validate)
- Depends on: ADR-0053 (agents through ACP), ADR-0031 (MCP tool server), ADR-0030 (local API policy)
- Amends: ADR-0031:
  - decision 5 is replaced: MCP servers are declared in ACP `session/new`, with no per-provider
    injector;
  - its v1 scope is narrowed to the bridge plus `delegate`; the read and propose tools follow.

## Context

A team is a list of members in `.fluid/teams.json` (`fluid_core::teams`). Each member has an id, a
role, a `provider_id`, and an optional model and instructions. The Teams page edits the file and
the teams assistant proposes changes to it, but no run ever uses a team.

ADR-0053 makes every agent an ACP session behind `AgentPort`. ACP has no way to carry sub-agent
definitions: `session/new` takes only a working directory and MCP servers. Each agent's native
sub-agents (`.claude/agents/`, opencode agents) use one provider and one format per agent.

The goal is a team whose members can use different providers and models. For example, Claude
reviews and opencode with a local Ollama model implements. fluid must see every member's work as
nested activity in the dock and in session analysis.

The ADR-0031 MCP server does not exist yet. There is no `fluid-mcp` crate and no `mcp` subcommand.

## Decision

1. **fluid is the orchestrator; agents delegate through one MCP tool.** A team run starts the team's
   lead as an ACP session, with the lead's provider and model. fluid declares its own MCP server in
   that session's `session/new`, with one tool:

   `delegate { member: string, task: string }`

   It returns the member's final answer as text. When the lead calls it, fluid:
   - starts a child ACP session for that member, with the member's provider and model;
   - prepends the member's instructions and role to the task;
   - returns the child's answer as the tool result.

   The tool never writes files itself. The child edits only as the run's trust and working
   directory allow (ADR-0040).
2. **Lead.** `Team` gains an optional `lead` (member id). When it is absent, the first member leads.
   Validation rejects a `lead` that names no member. This is a contract change: Rust struct, zod
   schema, fixtures and both sides' tests. The lead's prompt adds the roster (each member's id and
   role) and says to delegate with `delegate`. The roster is built by a pure function in
   `fluid-core`.
3. **v1 limits.** These keep the run understandable and the worktree safe.
   - **Depth 1.** Members get no `delegate` tool, so they cannot delegate in turn.
   - **One child at a time per run.** A second `delegate` call waits until the first finishes,
     because members share the task worktree. Parallel read-only members are a later step.
   - **Same scope as the lead.** A child runs in the lead's working directory, with the lead's
     trust and the same access table. Children never get more access than the lead.
   - **Stop cascades.** Stopping the lead cancels the active child first (ACP `session/cancel`),
     then the lead.
   - **Typed errors.** An unknown member or a failed child returns a typed MCP error to the lead.
     It does not end the run.
4. **Nesting.** The child's `AgentEvent`s reach the run's progress as
   `AgentEvent::Nested { parent: <tool call id of the lead's delegate call> }`. fluid links a
   delegation to that tool call by the run id, the tool name and the call's input. fluid records
   the delegation when the bridge forwards it, and the lead's ACP `tool_call` for
   `delegate` carries the same input. If the link cannot be made, events nest under a synthetic
   entry for that delegation. Nothing is dropped. `AgentEvent` does not change.
5. **MCP bridge: ADR-0031's design, smallest scope.**
   - **Crate and commands.** A new crate, `fluid-mcp`, built on rmcp, serves stdio. It is exposed
     as `fluid-coding mcp` (`fluid-cli`) and `cargo run -p fluid-server -- mcp`.
   - **Proxy.** The bridge proxies the running server over loopback HTTP:
     `POST /api/runs/{run}/delegate`, with body `{ member, task }` and answer
     `{ answer }` or a typed error.
   - **Auth.** A per-run token travels in the env variable `FLUID_MCP_TOKEN`, never in argv. The
     server checks it against the run's registry entry. ADR-0030 already lets requests without an
     `Origin` header through, and Host validation still applies.
   - **v1 tool list.** It contains `delegate` only. ADR-0031's read and propose tools follow on the
     same bridge.
6. **Declaration.** The ACP adapter declares the bridge as a stdio MCP server in `session/new` for
   the lead of a team run only: `command: <current exe>`, `args: ["mcp", "--server", <url>,
   "--run", <id>]`, `env: FLUID_MCP_TOKEN`. Runs without a team declare no MCP server, as today.
7. **Tracing (ADR-0047).** Each child gets its own fluid run span, nested under the lead's run. The
   span carries the same `fluid.conversation.id` and a `fluid.team.member` attribute.
8. **Entry points.** The dock and Start Work accept an optional team id. The Fluid Agent runs a team
   when one is given and a single agent otherwise. The UI adds a team picker next to the provider
   and model selectors. That UI goes through the designer agent (CLAUDE.md).

## Consequences

- Teams can mix providers and models; that is the point.
- The work is reviewable: every member's activity is nested in the dock and in the trace.
- MCP is wired for the first time. ADR-0031's other tools can ship on the same bridge with no new
  plumbing.
- Members run one after another, so a team run is slower than native parallel sub-agents. This is
  a deliberate v1 trade-off for a shared worktree.
- Team runs need the app or `fluid-server` running. The bridge has no standalone mode
  (ADR-0031).
- Each member is a new ACP process, so start-up cost adds up per delegation. Measure it before
  adding session reuse.
- The lead must actually call `delegate`. A model that ignores the roster does all the work itself.
  The prompt and the roster must make delegation the obvious path. Dogfood will tell.

## Verification plan

- `fluid-core` unit tests:
  - lead selection;
  - `lead` validation;
  - roster prompt;
  - delegation validation for an unknown member and for depth.
- Bridge tests (`fluid-mcp`):
  - `tools/list` returns exactly `delegate`;
  - a call maps to the route (mock HTTP);
  - a missing token or a stopped server gives a typed MCP error.
- Server tests with the fake ACP agent from ADR-0053:
  - a lead that calls `delegate` gets the child's answer;
  - child events arrive as `Nested` under the lead's call;
  - a second call waits for the first;
  - stop cancels the child, then the lead;
  - an unknown member is a typed error and the run continues.
- Dogfood: a team with an opencode lead and a Claude reviewer runs a Start Work task on
  fluid-coding. The reviewer's calls show nested in the dock.
- Gates from `CLAUDE.md`:
  - `cargo test --workspace`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo fmt --all -- --check`;
  - `cargo check -p fluid-core --target wasm32-unknown-unknown`;
  - `pnpm -r typecheck`;
  - `pnpm test`.

## Open questions

- Should a member's answer be summarised before it returns to the lead, to keep the lead's context
  small? Or is it returned whole?
- When parallel members arrive, should each member get its own worktree, merged by fluid? Or should
  parallelism be limited to read-only members?
- Should the Teams page offer "Run with this team" directly, or only the dock and Start Work?
