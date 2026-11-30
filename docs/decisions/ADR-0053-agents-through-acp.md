# ADR-0053 — Agents connect through the Agent Client Protocol behind `AgentPort`

- Status: accepted, implemented on branch `acp-switch-over`
- Date: 2026-11-30
- Deciders: Benoit (to validate)
- Amends: ADR-0024 (the Fluid Agent delegates to the ACP adapter), ADR-0040 (permissions are
  ACP answers, not CLI flags), ADR-0041 (streaming comes from ACP updates).
- Supersedes: ADR-0026 (the Ollama provider is removed), ADR-0042 (the `opencode serve` path is
  removed). `AgentPort`, `AgentEvent` and `RunProgress` are unchanged.

## Context

Every agent has its own adapter in `crates/fluid-server/src/agents/`. Together they come to about 3,250
lines:

- Claude Code is driven through `stream-json` and per-provider permission flags (ADR-0040, ADR-0041).
- opencode is driven through `opencode serve`, its HTTP API and its SSE events (ADR-0042, ADR-0044).
- Ollama is `ollama run <model>`, a bare model with no tools and plain-text output (ADR-0026).
- Codex and Copilot have no streaming and no permission mapping yet.

Each new agent repeats this work, and every format is external and changes without notice.

The [Agent Client Protocol](https://agentclientprotocol.com) (ACP) is a JSON-RPC protocol, over stdio,
between a client such as an editor or harness and a coding agent. In late 2026 it is spoken by:

- opencode, natively (`opencode acp`);
- Claude Code and Codex, through the adapters `@agentclientprotocol/claude-agent-acp` and
  `@agentclientprotocol/codex-acp` (Node packages);
- DeepSeek Harness (`dsh --profile acp`), which can also run Ollama and other OpenAI-compatible
  models inside its own agent loop;
- many other agents that fluid-coding has no adapter for.

A client creates a session with a working directory and a list of MCP servers, then sends prompts.
It receives `session/update` notifications: message chunks, thoughts, tool calls and their updates,
and plans. It answers `session/request_permission`. It can serve file reads and writes and terminals
itself, and it can cancel a turn. A Rust crate exists: `agent-client-protocol` (5.6.1 on crates.io),
with `agent-client-protocol-rmcp` for MCP.

DeepSeek Harness was considered as a replacement for the whole agent layer and rejected for that
role:

- It is a developer preview that announces breaking changes.
- It needs a Node runtime.
- It runs Claude Code and Codex only as one-shot sub-agents whose tool calls stay hidden. That would
  undo ADR-0041, ADR-0042 and ADR-0047.

Through ACP, it remains one provider among others.

## Decision

1. **`AgentPort` stays the boundary.** ACP is an adapter behind it, not a replacement. The domain
   keeps `AgentEvent` and `RunProgress`, and no ACP type crosses into `fluid-core`. `fake` stays the
   test double. This follows AGENTS.md rule 5: agents are guests behind one port.
2. **One generic ACP adapter.** A new module, `crates/fluid-server/src/agents/acp/`, starts an ACP
   agent command, runs `initialize` then `session/new` with the run's working directory, sends the
   prompt, maps updates to events, and ends on the turn's stop reason. Its files are split by
   process, client, mapping and permissions, each under 300 lines. It uses the
   `agent-client-protocol` crate unless the probe in step 0 below rules it out.
3. **Event mapping is pure and tested on fixtures.**
   - `agent_message_chunk` maps to `AgentEvent::Text`.
   - `tool_call` maps to `AgentEvent::ToolStarted`.
   - `tool_call_update` with status `completed` or `failed` maps to `AgentEvent::ToolFinished`.
   - The ACP session id maps to `AgentEvent::Session`.

   Plans, thoughts, sub-agent nesting, questions and usage are mapped only where step 0 shows a
   stable shape. Anything unknown is logged and skipped, never treated as fatal. The mapper lives in
   `fluid-server`, because the wire format is external. It sits next to the existing parsers and is
   pinned by recorded fixtures.
4. **Permissions come from fluid, not from agent flags.** `session/request_permission` is answered
   from the ADR-0040 access table:
   - In a task worktree under `auto` trust, the adapter allows once.
   - Under `edit` trust, it allows edits and writes and rejects the rest.
   - Everywhere else, including the dock, intake and the main checkout, it rejects.

   When the agent uses the client's file methods (`fs/read_text_file` and `fs/write_text_file`),
   fluid serves them and refuses any path outside the run's working directory. The worktree
   boundary then becomes enforced instead of prompt-only. The ADR does not claim this for agents
   that write files with their own tools.
5. **MCP goes through the session.** Once the ADR-0031 tool server exists, it is declared in
   `session/new` for every ACP agent. No agent-specific MCP configuration is written.
6. **Providers are configured, not coded.** An ACP provider in General settings is a command and its
   arguments:
   - opencode: `opencode acp`;
   - Claude Code: `claude-agent-acp`;
   - Codex: `codex-acp`;
   - DeepSeek Harness: `dsh --profile acp`.

   Model choice uses ACP configuration options or model selection, not argv. The Fluid Agent
   (ADR-0024) delegates to the ACP adapter when the selected provider is an ACP provider.
7. **Tracing is kept.** The spawn keeps `OTEL_RESOURCE_ATTRIBUTES=fluid.conversation.id=<chat>`, and
   fluid keeps writing its own run span (ADR-0047). Whether the wrapped CLIs still export their own
   spans through an ACP adapter must be checked for each provider in step 0.
8. **ACP only, in one change.** The user decided on 2026-11-30 to drop every provider-specific
   connector instead of migrating one provider at a time. The following are deleted:
   - the CLI adapter in `agents/cli/`, including the `stream-json` parsing, the plain-text
     mapping and the Ollama usage parsing;
   - the `opencode serve` path;
   - the Ollama provider and its model discovery.

   No setting keeps the old paths. Every provider in General settings is an ACP agent command.
   Ollama is reached through an ACP agent that is configured with an Ollama model, such as opencode
   or DSH. The work lands as three branches:
   - the ACP adapter;
   - the provider catalogue, contracts and UI;
   - the switch-over that wires the adapter and deletes the old code.

### Parity checklist (per provider)

A row that ACP cannot meet is not a blocker. It is written down as a known gap in STATUS.md and in
the implementation notes of this ADR.

| Behaviour | Today's source | Target over ACP |
|---|---|---|
| Text streams while written | ADR-0041 | yes |
| A running tool shows before it finishes | ADR-0042 | yes |
| Sub-agent calls nest under their call | ADR-0042 | yes, or the gap is documented |
| Questions are answered in the dock | ADR-0044 | yes, or the gap is documented |
| Token usage is reported | ADR-0047 | yes, or provider spans cover it |
| Provider spans join the chat's trace | ADR-0047 | yes |
| Stop ends the run and its processes | ADR-0042 | yes (`session/cancel`, then process group) |
| Access table and worktree-only writes | ADR-0040 | yes |

## Consequences

- A new agent that speaks ACP needs a settings entry, not code. The Claude, opencode and Ollama
  specific code shrinks once each provider passes the gate.
- Ollama gains tools, because it runs inside an agent loop instead of answering a bare prompt.
- The Claude and Codex adapters are Node packages, so these providers need Node and the adapter
  installed. Settings must report a missing adapter instead of failing silently.
- Each adapter may lag its native CLI. Examples are Claude's permission modes and hooks, and
  opencode's agent modes. The gate makes such lag visible before an adapter is deleted.
- ACP changes quickly; the crate is already at major version 5. The crate version and the agent
  versions are pinned, and the fixtures record each version.
- One more process layer sits between fluid and Claude or Codex, so start-up time must be measured.

## Verification plan

- Step 0 probe: for opencode, `claude-agent-acp`, `codex-acp` and `dsh --profile acp`, record a run
  that covers each of the following, and note which ones are absent:
  - text;
  - a long shell call;
  - a sub-agent;
  - a question;
  - a permission request;
  - cancellation;
  - usage.

  Store the recordings in `crates/fluid-server/fixtures/acp/`.
- Unit tests: the mapper runs on every fixture. The permission answers are checked for each cell of
  the ADR-0040 table. A path outside the worktree is refused in `fs/write_text_file`.
- A fake ACP agent over stdio exercises a whole run: start, stream, permission, cancel, and an agent
  that exits early.
- Dogfood: a Start Work task runs through opencode-over-ACP with a 25-second shell call and a
  sub-agent. The run is compared side by side with the current opencode path.
- Gates from `CLAUDE.md`: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --all -- --check`, `pnpm test`, `pnpm -r typecheck`.

## Open questions

- Does ACP have a stable way to ask the user a structured question (ADR-0044)? Or are questions only
  permission requests?
- Do `claude-agent-acp` and `codex-acp` honour `OTEL_RESOURCE_ATTRIBUTES` and still export provider
  spans?
- Should fluid answer the terminal methods (`terminal/*`) and run commands itself in the worktree?
  Or should it leave shell execution to the agent?
- One ACP process per run, or one long-lived process with a session per run?

## Implementation notes

What the code does, where it differs from the plan above:

- Every run goes through `agents/acp/`. `fluid` resolves the selected provider and its command (a saved
  override wins), takes the model from the chat request or the provider's saved `model_choices`, and
  calls `acp::run`. `opencode` and `claude-code` registry ids stay, now backed by ACP, so
  `.fluid/teams.json` still validates. `fake` stays as the test double.
- Deleted: `agents/cli/` (argv spawn, `stream-json` and plain-text parsing, Ollama usage, the
  `opencode serve` client and its fixtures), the per-provider permission flags of ADR-0040 (permissions
  are ACP answers), `RunTelemetry::args` (`--standalone`), and `settings::command_for_model`.
- Moved: `runs.rs` and `access.rs` to `agents/`; the prompt builder and the final-answer parser to
  `agents/acp/` (`prompt.rs`, `answer.rs`), with their tests.
- Telemetry (ADR-0047): `OTEL_RESOURCE_ATTRIBUTES` injection and fluid's run span stay. `AgentEvent`,
  `AgentPort` and `RunProgress` are unchanged.
- `process_path` also searches `npm prefix -g`/bin (asked once, only if npm is found),
  `~/.npm-global/bin`, `~/.volta/bin` and the newest Node under `~/.nvm`.
- Crate pin: `agent-client-protocol =5.6.1` with feature `unstable_end_turn_token_usage`.
- Gaps:
  - no sub-agent nesting over ACP;
  - worktree confinement is enforced only for agents that use the ACP file methods;
  - `auth_required` is not handled;
  - opencode (`real_opencode_acp_run_answers`) and Claude through `claude-agent-acp` 0.113.0
    (`real_claude_team_run`, `real_claude_acp_read_only_run_answers_with_the_contract`) were exercised for
    real; Codex, Copilot and DSH are unverified, and the DSH command is unconfirmed;
  - Claude's `Agent`/`Task` sub-calls carry `_meta.claudeCode.parentToolUseId`, which is not used yet;
  - Claude's `--add-dir` grant for attachments outside the worktree is gone.
- Session mode (`agents/acp/mode.rs`): claude-agent-acp 0.113.0 starts in `auto`, where Claude decides
  its own permissions. A probe outside fluid, rejecting every request, showed that Claude wrote a file
  in `auto` without asking. After `session/set_mode default` it asked (`kind: edit`), and the rejection
  held. fluid therefore switches every session to a mode that asks before changes when the agent
  advertises one:
  - `read-only` (for read-only runs);
  - `default`.

  It does this before the first prompt, so the ADR-0040 access table answers each change. opencode
  advertises no such mode and asks nothing by default, so its runs stay confined by the prompt only,
  as they were before ACP.
- Claude, given an impossible write in a read-only run, proposed a patch whose hunks had no lines.
  The answer parser rejected it and the run returned the whole fenced JSON as one message. The
  patch was lost. The prompt's patch contract needs tightening.
