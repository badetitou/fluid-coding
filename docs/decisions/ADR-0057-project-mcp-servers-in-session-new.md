# ADR-0057 — A project's MCP servers are declared in ACP `session/new`

- Status: proposed
- Date: 2026-12-01
- Reset note: ADR-0031 and ADR-0055 are archived and teams were removed by [ADR-0063](./ADR-0063-reset-foundations.md); MCP servers come from the Tools port.
- Deciders: Benoit (to validate)
- Amends: ADR-0031 §5 (config injection), builds on ADR-0052 (pharo projects) and ADR-0054 (ACP)

## Context

ADR-0031 §5 planned one `McpInjector` per CLI, each writing a run file
(`--mcp-config`, `codex -c mcp_servers…`, `OPENCODE_CONFIG`). Since ADR-0054 every agent run is one
ACP session, and ACP's `session/new` carries a typed `mcpServers` list that the opencode, Claude Code
and Codex adapters all honour. ADR-0055 already declares fluid's own bridge there for a team lead.
A `pharo` project (ADR-0052) needs the PLexus MCP server (`pharoConfig.command`, default
`npx --yes @evref-bl/plexus mcp --project .`) in its runs; the pharo-agent plugin already ships the
server's tools and skills, so copying them into the repo is ruled out.

## Decision

1. `agents::tool_servers::for_project` turns the active project into a list of stdio servers
   (`McpServerSpec { name, command, args, env }`). A `local` project declares none; a `pharo` project
   declares one server named `pharo`, its argv taken verbatim from the validated
   `pharoConfig.command` (so the PLexus version is the config's), the program resolved on the same
   PATH agents are spawned with.
2. The ACP adapter sends these servers, plus fluid's bridge for a team lead, in `session/new`. That
   is the single injection point for every provider: no user config (`~/.claude.json`,
   `~/.codex/config.toml`) and no versioned repo file (`opencode.json`) is written, and no run file
   is needed.
3. Chat runs and task starts compute the list before anything spawns (a task start before its
   worktree). An empty command or a program missing from PATH refuses the run with a typed
   `pharo-live:` message; the run never proceeds without the server or falls back to the static
   Tonel provider. An image that is down is reported by PLexus itself as an MCP tool error.
4. The calls show in session analysis through the existing `mcp.server` span attribute, grouped
   under a `pharo` node.

## Consequences

- One code path instead of three provider-specific injectors; nothing to verify per CLI beyond its
  ACP adapter honouring `mcpServers`.
- An agent spoken to outside ACP (a CLI launched by hand) does not get the server; that is the
  user's own config, as before.
- Team members started by `delegate` do not declare project servers yet; only the lead does.
- `GET /api/languages/plugins` and the Agents screen showing `pharo-live` with its observed state are
  a follow-up: the manifest has no state field yet.

## Alternatives considered

- **Per-provider run files (ADR-0031 §5).** Rejected: three formats to maintain, two unverified,
  while ACP already carries the same data typed.
- **Fall back to `pharo-static` when PLexus cannot start.** Rejected: a pharo project has no local
  Tonel checkout (ADR-0052), and a silent fallback would hide the failure.
