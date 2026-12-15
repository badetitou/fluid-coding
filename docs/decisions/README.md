# Decision records

ADRs in force. Start with 0063 (the reset) and 0064 (the kernel ports); the others describe features the
reset kept. [`archive/`](./archive/) holds the earlier ADRs whose decisions no longer govern the code: they are
history, not rules, and a decision in them comes back only through a new ADR. A kept ADR may still cite an
archived one as background; that citation is history too, and the kept ADR's own note says which of its
parts the reset removed.

An ADR is immutable once accepted. A changed decision gets a new ADR that supersedes the old one.

## Kernel

| ADR | Decision | Status |
| --- | --- | --- |
| [0063](./ADR-0063-reset-foundations.md) | Reset: one Model, Structure as a library plugin, a plugin kernel fed by the marketplace | proposed |
| [0064](./ADR-0064-kernel-ports.md) | Kernel ports: six ports (Workspace, Analysis, View, Agent, Forge, Tools), one manifest, one registry | proposed |
| [0081](./ADR-0081-architectural-map.md) | Architectural map: containment tree, relations lifted on the server, tags through a trait (`tags.map`) | proposed |
| [0013](./ADR-0013-plugin-delivery-tiers.md) | Plugins ship as web, WASM or native Rust with one manifest (WASM tier superseded by 0064) | accepted |
| [0060](./ADR-0060-plugin-marketplace.md) | Plugin marketplace: a plain-file catalog, checksum-verified installs, `.fluid/plugins.json` | proposed |
| [0054](./ADR-0054-agents-through-acp.md) | Agents connect through the Agent Client Protocol | accepted |
| [0070](./ADR-0070-tag-manager.md) | Tag manager: project-level tags in `.fluid/tags.json`, resolved in Rust, plugins opt in | proposed |
| [0057](./ADR-0057-project-mcp-servers-in-session-new.md) | A project's MCP servers are declared in ACP `session/new` | proposed |
| [0034](./ADR-0034-generated-contracts.md) | TypeScript contracts are generated from Rust wire structs (ts-rs) | proposed |
| [0010](./ADR-0010-rust-core-wasm.md) | Rust backend, pure core that compiles to wasm32, FAF budgets | accepted |

## Workflow, forge and settings

| ADR | Decision | Status |
| --- | --- | --- |
| [0011](./ADR-0011-task-tracking.md) | One normalized task board for local, GitHub and GitLab | accepted |
| [0014](./ADR-0014-projects-and-multi-repo-workspaces.md) | Projects are multi-repo local workspaces | accepted |
| [0015](./ADR-0015-first-run-project-setup.md) | First-run setup by guided form or chat | accepted |
| [0016](./ADR-0016-forge-accounts-and-review.md) | Connected forge accounts and reviews | accepted |
| [0018](./ADR-0018-forge-device-flow-and-issue-sync.md) | GitHub/GitLab device flow and issue snapshots | accepted |
| [0019](./ADR-0019-bundled-forge-client-ids.md) | Bundled forge OAuth client ids | accepted |
| [0021](./ADR-0021-forge-home-outside-workspace.md) | Forge secrets live in the user's fluid home | accepted |
| [0023](./ADR-0023-forge-issue-creation.md) | Board creation goes to the connected forge, else the local kanban | accepted |
| [0083](./ADR-0083-parent-task-orchestration.md) | A parent task in progress orchestrates its sub-tasks as a stacked chain of requests | proposed |
| [0022](./ADR-0022-general-settings-home.md) | General settings live in the user's fluid home | accepted |
| [0036](./ADR-0036-settings-scope-single-source.md) | One source of truth for project trust and settings | accepted |
| [0058](./ADR-0058-trust-modes-task-ask-auto.md) | Trust modes are `task` · `ask` · `auto` | proposed |
| [0032](./ADR-0032-local-task-status-and-persistence.md) | Local task statuses and file persistence | proposed |
| [0029](./ADR-0029-start-work-task-worktree.md) | Start Work runs the agent in a per-task worktree | accepted |
| [0040](./ADR-0040-agents-edit-task-worktree.md) | Agents edit and run checks inside the task worktree | proposed |
| [0043](./ADR-0043-review-target-branch.md) | Review a task branch from the topbar; finished tasks move to In Review | proposed |
| [0056](./ADR-0056-review-starts-on-the-task.md) | Review starts on the task | accepted |
| [0065](./ADR-0065-review-progress-state.md) | Review progress state: a personal file per (project, repo, base, branch), marks tied to a content hash | accepted |
| [0066](./ADR-0066-review-plugin-contract.md) | Review plugin contract: result shapes, review input, built-in first | accepted |
| [0068](./ADR-0068-remove-review-scope-bar.md) | The Review page has no scope bar | accepted |
| [0069](./ADR-0069-shell-resolves-attachment-paths.md) | The native shell resolves attachment paths | proposed |
| [0067](./ADR-0067-inspect-entity.md) | Inspect an entity: one kernel endpoint, sections contributed by plugins | proposed |
| [0035](./ADR-0035-task-intake-chat.md) | Task intake: explain an issue to the agent, then create it | accepted |
| [0045](./ADR-0045-streamed-task-intake.md) | Task intake runs durably in the background and streams | accepted |
| [0051](./ADR-0051-intake-questions-in-contract.md) | Task intake asks questions in the reply contract | proposed |
| [0044](./ADR-0044-agent-questions-in-dock.md) | Agent questions are answered in the dock | proposed |
| [0038](./ADR-0038-shared-chat-field.md) | Home and the dock share one chat field | accepted |
| [0052](./ADR-0052-pharo-remote-repo-metadata-root.md) | A remote Pharo repository is a metadata-only project | accepted |
| [0049](./ADR-0049-attachments-by-reference.md) | Chat attachments are read by reference | proposed |
| [0049](./ADR-0049-changes-tree-view.md) | Changes has a List/Tree toggle | accepted |
| [0049](./ADR-0049-device-pairing.md) | Pair a phone on the local network with a QR code | accepted |

## Sessions, shell and budgets

| ADR | Decision | Status |
| --- | --- | --- |
| [0027](./ADR-0027-genai-trace-model.md) | Local GenAI trace model from loopback OTLP spans | accepted |
| [0028](./ADR-0028-session-analysis-rendering.md) | Session analysis uses a lazy React Flow canvas | accepted |
| [0046](./ADR-0046-analysis-from-transcript.md) | Session analysis falls back to the chat transcript | proposed |
| [0085](./ADR-0085-genai-telemetry-conventions.md) | GenAI telemetry follows the OpenTelemetry GenAI conventions (amends 0027, 0046) | proposed |
| [0086](./ADR-0086-run-timeline-coding-agent-timeline.md) | The Run timeline is drawn by coding-agent-timeline, fed by mapped telemetry (amends 0085) | proposed |
| [0086](./ADR-0086-refactoring-aware-review.md) | Refactoring-aware review: built-in `refactorings` annotation producer (amends 0065) | proposed |
| [0048](./ADR-0048-analysis-tree-layout.md) | The analysis canvas is a linked tree, down or right | proposed |
| [0030](./ADR-0030-local-api-origin-policy.md) | Local API origin allow-list and Host validation | accepted |
| [0020](./ADR-0020-native-shell-external-links.md) | The native shell hands external links to the OS | accepted |
| [0025](./ADR-0025-macos-unified-titlebar.md) | macOS unified title bar | accepted |
| [0053](./ADR-0053-bundle-budget-ui-standardisation.md) | Initial JS budget is 160 KB gzip (budget superseded by 0082) | accepted |
| [0082](./ADR-0082-shadcn-tailwind-ui.md) | The web UI is built with shadcn/ui, Tailwind and Radix | accepted |
| [0083](./ADR-0083-run-activity-in-session-summary.md) | The session summary carries the last run's activity | accepted |
| [0084](./ADR-0084-first-action-replaces-home.md) | The app opens on the first action; Home is retired | accepted |
