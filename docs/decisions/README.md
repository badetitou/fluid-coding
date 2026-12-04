# Decision records

| ADR | Decision | Status |
| --- | --- | --- |
| [0001](./ADR-0001-second-shell.md) | fluid-coding is a second shell on a shared platform | accepted |
| [0002](./ADR-0002-structure-workbench.md) | Structure map is home; Miller columns inspect | accepted |
| [0003](./ADR-0003-code-graph.md) | Merge Model, Structure and git into one code graph | accepted |
| [0004](./ADR-0004-repo-annotations.md) | Tags and views are files in `.fluid/` | accepted |
| [0005](./ADR-0005-agent-integration.md) | MCP first, `AgentPort` for in-app agents | accepted |
| [0006](./ADR-0006-local-first.md) | Local single executable first; desktop/hosted later | accepted |
| [0007](./ADR-0007-change-brief-trust.md) | Change Briefs and explicit trust modes | accepted |
| [0008](./ADR-0008-plugin-kinds.md) | Typed plugin kinds, SDK and sandboxing | accepted |
| [0009](./ADR-0009-p0-extraction.md) | Behavior-preserving platform extraction from fluid | accepted |
| [0010](./ADR-0010-rust-core-wasm.md) | Rust backend, pure WASM core, FAF budgets | accepted |
| [0011](./ADR-0011-task-tracking.md) | One normalized task board for local, GitHub and GitLab | accepted |
| [0012](./ADR-0012-poc-scope.md) | First POC includes editing, adapters, Monaco/LSP, more providers and LLM narrative | accepted |
| [0013](./ADR-0013-plugin-delivery-tiers.md) | Plugins ship as web, WASM or native Rust with one manifest | accepted |
| [0014](./ADR-0014-projects-and-multi-repo-workspaces.md) | Projects are multi-repo local workspaces | accepted |
| [0015](./ADR-0015-first-run-project-setup.md) | First-run setup by guided form or chat | accepted |
| [0016](./ADR-0016-forge-accounts-and-review.md) | Connected forge accounts and read-only reviews | accepted |
| [0017](./ADR-0017-github-device-flow-and-issues.md) | GitHub device flow and issue snapshots | accepted |
| [0018](./ADR-0018-forge-device-flow-and-issue-sync.md) | GitHub/GitLab device flow and issue snapshots | accepted |
| [0019](./ADR-0019-bundled-forge-client-ids.md) | Bundled forge OAuth client ids | accepted |
| [0020](./ADR-0020-native-shell-external-links.md) | Native shell hands external links to the OS | accepted |
| [0021](./ADR-0021-forge-home-outside-workspace.md) | Forge secrets live in the user's fluid home | accepted |
| [0026](./ADR-0026-ollama-provider.md) | Ollama is a selectable local LLM provider | superseded by 0054 |
| [0027](./ADR-0027-genai-trace-model.md) | Local GenAI trace model from loopback OTLP spans | accepted |
| [0028](./ADR-0028-session-analysis-rendering.md) | Session analysis uses a lazy React Flow canvas | accepted |
| [0030](./ADR-0030-local-api-origin-policy.md) | Local API origin allow-list and Host validation | accepted |
| [0032](./ADR-0032-local-task-status-and-persistence.md) | Local task statuses and file persistence | proposed |
| [0033](./ADR-0033-single-analysis-engine.md) | One analysis engine: the Model computes, fluid-core projects | proposed |
| [0031](./ADR-0031-mcp-tool-server.md) | MCP tool server: stdio bridge `fluid-coding mcp` proxying fluid-server | proposed |
| [0034](./ADR-0034-generated-contracts.md) | TypeScript contracts are generated from Rust wire structs (ts-rs) | proposed |
| [0035](./ADR-0035-task-intake-chat.md) | Task intake: explain an issue to the agent, then create it | accepted |
| [0036](./ADR-0036-settings-scope-single-source.md) | One source of truth for project trust and settings | accepted |
| [0037](./ADR-0037-tool-catalog-source-of-truth.md) | The tool catalogue comes from the running server | accepted |
| [0040](./ADR-0040-agents-edit-task-worktree.md) | Agents edit and run checks inside the task worktree | proposed |
| [0041](./ADR-0041-streamed-agent-runs.md) | Agent runs stream their tool calls and text into the conversation | proposed |
| [0042](./ADR-0042-opencode-live-events.md) | opencode runs report live tool calls through `opencode serve` | superseded by 0054 |
| [0043](./ADR-0043-review-target-branch.md) | Review a task branch from the topbar; finished tasks move to In Review | proposed |
| [0044](./ADR-0044-agent-questions-in-dock.md) | Agent questions are answered in the dock | proposed |
| [0046](./ADR-0046-analysis-from-transcript.md) | Session analysis falls back to the chat transcript | proposed |
| [0047](./ADR-0047-every-run-traced.md) | Every agent run is traced: Claude, opencode and Ollama | proposed |
| [0048](./ADR-0048-analysis-tree-layout.md) | The analysis canvas is a linked tree, down or right | proposed |
| [0049](./ADR-0049-attachments-by-reference.md) | Chat attachments are read by reference from outside the project | proposed |
| [0049](./ADR-0049-device-pairing.md) | Pair a phone on the local network with a QR code and a device session | accepted |
| [0051](./ADR-0051-intake-questions-in-contract.md) | Task intake asks questions in the reply contract | proposed |
| [0053](./ADR-0053-bundle-budget-ui-standardisation.md) | Initial JS budget raised to 160 KB gzip for UI standardisation | accepted |
| [0054](./ADR-0054-agents-through-acp.md) | Agents connect through the Agent Client Protocol behind `AgentPort` | accepted |
| [0055](./ADR-0055-team-runs-orchestrated-by-fluid.md) | Team runs are orchestrated by fluid over ACP and one MCP `delegate` tool | proposed |
| [0056](./ADR-0056-review-starts-on-the-task.md) | Review starts on the task; the topbar selector becomes the "Review a branch" menu | accepted |
| [0057](./ADR-0057-project-mcp-servers-in-session-new.md) | A project's MCP servers (PLexus `pharo`) are declared in ACP `session/new` | proposed |
| [0058](./ADR-0058-trust-modes-task-ask-auto.md) | Trust modes are `task` · `ask` · `auto`; legacy `propose`/`edit` are refused | proposed |
| [0059](./ADR-0059-review-tab-plugins.md) | Review tabs are plugins: a `ReviewTab` port and `.fluid/plugins/` manifests | proposed |
| [0060](./ADR-0060-plugin-marketplace.md) | Plugin marketplace: a plain-file catalog, checksum-verified installs, `.fluid/plugins.json` | proposed |
| [0061](./ADR-0061-structure-binary-bridge.md) | Structure runs behind a pinned-version subprocess bridge in `fluid-index` | proposed |
| [0062](./ADR-0062-structure-sole-cell-classifier.md) | Structure is the only cell classifier; `.fluid/matrix.json` is demoted (amends 0033) | proposed |
| [0063](./ADR-0063-reset-foundations.md) | Reset: one Model, Structure as a library plugin, a plugin kernel fed by the marketplace | proposed |
| [0064](./ADR-0064-kernel-ports.md) | Kernel ports: six ports (Workspace, Analysis, View, Agent, Forge, Tools), one manifest, one registry | proposed |

ADRs are immutable once accepted. A changed decision gets a new ADR that supersedes the old one.
