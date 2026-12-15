# Changelog

All notable changes to fluid-coding are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow the `v*` release tags.

## [Unreleased]

### Changed

- Content capture is a set of opt-in levels (`messages`, `tool-args`, `results`) instead of one switch;
  a stored `captureGenAiContent: true` keeps all three, and a value cut at the cap is marked.

## [0.1.0-alpha.6] - 2026-12-14

### Added

- **Board by agent state**: the Board groups work into Needs you, Running and Ready for review, with
  live run cards that show model, tool counters and a step timeline. A parent task can orchestrate its
  sub-tasks as a stacked chain ([ADR-0083](./docs/decisions/ADR-0083-parent-task-orchestration.md)), with
  chain progress on the parent card and a board switch to turn it on.
- **AI review page** (`/ai-review`): AI views in the same tab bar as Review; the selected sessions stay
  when you switch tabs.
- **Architectural map and tags** ([ADR-0070](./docs/decisions/ADR-0070-tag-manager.md),
  [ADR-0081](./docs/decisions/ADR-0081-architectural-map.md)): `.fluid/tags.json` stores tags and rules,
  a Tags page edits them, and the architectural map groups entities by containment or tag.
- **Ambient agent rail and fleet view**: `/api/now` lists agent sessions with their run state and an
  ordered needs-you list; the shell shows the fleet beside the work.
- **Mobile agent chat**: the agent chat opens as a sheet on phones.
- **Semantic navigation glyphs**: the narrow rail draws a distinct stroke icon for each destination
  (home, structure tree, code brackets, diff file, tag, checklist, gear) instead of abstract squares
  and circles, while keeping tooltips, accessible labels and the 36 px width.

### Changed

- **Web UI on shadcn/ui, Tailwind and Radix** ([ADR-0082](./docs/decisions/ADR-0082-shadcn-tailwind-ui.md)):
  the coding shell's components move to the shared primitives.
- **Open on the first action**: the app opens straight on the first action, and the Home destination is
  retired.
- **Usage recorded on every chat turn**: each turn stores its usage, duration and model.
- **Attach files from the native panel** ([ADR-0069](./docs/decisions/ADR-0069-shell-resolves-attachment-paths.md)):
  in the macOS shell the composer's Attach button opens the file panel, and a file dropped on the window
  or copied in Finder and pasted in the prompt becomes an attachment chip. The server still reads the file
  by reference; a plain browser keeps the pasted-path field, since it cannot expose a path.
- **General settings apply as you change them**: theme, rail position, provider, command overrides and
  trace toggles update the UI and the Agent dock immediately, then persist through one debounced,
  serialized write. The Save button is gone and failures surface inline.
- Initial JS is 202.0 KiB gzip against a 220 KiB budget (was 148.8 KiB); Monaco and the analysis canvas remain non-initial.

### Fixed

- A forge issue keeps its branch after a board refresh once its worktree exists, so its card offers
  Review and the Changes decision bar can push the branch and open the pull request (#206).
- Clearing a command override no longer writes an empty command: a transient empty text-field state
  stays local until a real value is typed.

## [0.1.0-alpha.5] - 2026-11-26

### Added

- **Session analysis** ([ADR-0028](./docs/decisions/ADR-0028-session-analysis-rendering.md)): a lazy
  `/analysis` route renders a session or a multi-selection on a React Flow canvas. Tool calls are
  aggregated into one intensity-coded arrow per segment, subagent groups expand with breadcrumbs, and
  an inspector shows span details. Layout is computed in Rust; the 85.7 KiB gzip chunk is non-initial.
- **Local GenAI traces** ([ADR-0027](./docs/decisions/ADR-0027-genai-trace-model.md)): a loopback-only
  OTLP/HTTP JSON receiver normalizes a pinned semantic-convention subset into
  `.fluid-coding/traces/*.jsonl`, injects its endpoint into spawned provider CLIs, and serves
  `GET /api/session-analysis` in one batched request. Prompt and tool payload capture is opt-in via
  `captureGenAiContent`.
- **Ollama provider** ([ADR-0026](./docs/decisions/archive/ADR-0026-ollama-provider.md)): Settings → General
  now lists five providers. Installed models are read from Ollama's local `/api/tags`, the first one
  is proposed, and the saved choice is remembered as a command override. No model name is hard-coded
  and a stopped daemon yields an empty list.
- **Real Fluid Agent** ([ADR-0024](./docs/decisions/archive/ADR-0024-fluid-agent-selected-provider.md)): the
  dock's `fluid` plugin spawns the provider configured in General settings in the active project root,
  maps JSON or plain text to a validated `AgentResponse`, and surfaces CLI errors. With no provider
  selected the run is refused; `fake` is demo-only.
- **Forge issue creation** ([ADR-0023](./docs/decisions/ADR-0023-forge-issue-creation.md)):
  `POST /api/tasks` defaults to `source: auto`, posting a real GitHub or GitLab issue for the active
  repository when an account is connected, and falling back to the local kanban otherwise. Explicit
  targets and a typed missing-connection error keep routing predictable; the Board reports where
  each issue landed.
- **Unified macOS title bar** ([ADR-0025](./docs/decisions/ADR-0025-macos-unified-titlebar.md)):
  the native window uses a transparent/hidden title and a full-size content view, with an AppKit drag
  strip because WKWebView ignores `-webkit-app-region`. A `data-shell="mac"` marker scopes the CSS
  safe area to the desktop shell, and the strip is hidden in fullscreen.
- **Resizable agent dock**: drag the left divider (320–720 px) or use the keyboard; double-click
  resets the width, which is remembered in browser-local shell state. A top-bar icon toggles the dock.
- **Richer status bar**: `GET /api/health` exposes validated counts for symbols, cells, layers,
  domains, tags, tasks and changed files, plus project/generation facts. The bar expands them, links
  to Changes/Tags/Tasks/Code/setup, and can reload the workspace.
- **Shared session contracts**: zod schemas and fixtures for spans, traces and session graphs are
  exported from `packages/contracts`, with matching Rust structs and a documented wire format in
  `docs/contracts/session-graph.md`.
- **Benchmark harness** for pure `fluid-core` matrix/impact and session-graph paths.

### Changed

- Provider defaults now request machine-readable CLI output; command overrides win over provider
  defaults, and Ollama commands are built from discovered models only when saved.
- General settings carry `session_tracing` (on by default) and `capture_gen_ai_content` (off by
  default); the settings view discovers local models and proposes a concrete command.
- Agent adapters are configured through `AgentPort` instead of hard-coded CLI shells, and every
  advertised plugin id resolves to a runtime adapter.
- Initial JS is 148.4 KiB gzip: Monaco and the analysis canvas remain non-initial chunks.
- `fluid-core` stays pure and wasm-checkable; Rust modules are split to ≤300 lines, including the new
  `session_graph/` package.
- Demo mode now says there is no server instead of printing invented statistics.

### Fixed

- The unified diff scrolls as one block, with a Scroll/Wrap toggle instead of per-line scrollbars.
- Task cards show only http(s) issue URLs as links; other schemes from the wire are ignored.
- Board creation reports a typed error when an explicitly requested forge is not connected, and
  rejects sub-tasks and milestones for remote issues.
- `parseHealth` validates every server field and rejects malformed payloads instead of rendering
  partial state.

### Documentation

- Added ADR-0023 through ADR-0028 for forge creation, the Fluid Agent, the macOS title bar, Ollama,
  GenAI traces and session-analysis rendering.
- Added the session-analysis implementation plan under `docs/plans/session-analysis/`.
- Updated `STATUS.md`, architecture, wire-contract, performance, settings and real-project docs.

Dogfood surfaces for this batch: the agent dock, Board, General settings, status bar and the
installed macOS shell.
