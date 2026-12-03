# Status

Updated: 2026-12-03

## Now

- Target user workflow (chat → Todo → Start work / autowork → Review → main), with status per step:
  [docs/workflow.md](./docs/workflow.md). Steps 1–5.1 and 4.2 (global autowork queue, v1) exist;
  merge into `main` is next.
- Design locked: Structure workbench, MCP + opencode + Claude Code through one `AgentPort`,
  `.fluid/` tags, extracted fluid platform.
- **First POC scope is the full loop, not a read-only viewer** ([ADR-0012](./docs/decisions/ADR-0012-poc-scope.md)):
  chat patch proposals + checkpoints, real agent adapters, Monaco/LSP with “Open in VS Code” escape
  hatch, TS/JS + Java + Pharo providers, and optional LLM narrative.
- **Rust-first backend with a WASM-compatible pure core. FAF.** All extensions are typed plugins:
  agent, language, narrative and editor ports defined in `fluid-core`.
- **Task tracking decision adopted ([ADR-0011](./docs/decisions/ADR-0011-task-tracking.md)): one
  normalized Task domain for local, GitHub and GitLab workflows; local writes only.**
- **Sub-tasks nest on the Board and in the task panel (#150, `docs/design/sub-task-nesting.md`).**
  `fluid-core` `tasks/nesting.rs` derives `childItems`, `childCounts` and `parentTitle`/`parentStatus` from
  `parent` links (local and forge alike); a parent card shows progress and an expandable child list, a
  sub-task shows a parent chip, and the panel lists sub-tasks with a breadcrumb and Back (Alt+Left).
  Moving a parent to Done with open children returns `openChildren`; nothing cascades.
- Local installable app delivered: embedded web in a Rust binary, macOS `.app`, local install script
  and a fluid-derived logo. Dogfood target is the installed app, not only `pnpm dev`.
- **Private prerelease**: `v0.1.0-alpha.5`, arm64 `.app` archive plus `SHA256SUMS.txt`. It opens a
  native macOS window (WKWebView), no longer a browser, and loads a configured project from real
  files. On top of setup anchored on the current project, six themes (including fluid's `badetitou`),
  macOS Edit shortcuts, connected forge accounts/review and the `badetitou/model` bridge, it adds
  session analysis from local OTLP traces, a settings-driven Fluid Agent,
  forge issue creation from the Board, a resizable dock and a unified macOS title bar. There is no
  Apple Intel build.
- Release bundles are re-signed after assembly and verified in CI. The first archive failed on macOS
  with “application is damaged”: the cargo binary's linker signature had no resource seal. Testers
  clear the browser quarantine once with `xattr -cr /Applications/fluid-coding.app`.
- Showcase vitrine live at https://badetitou.github.io/fluid-coding-site/ from the public
  `badetitou/fluid-coding-site` repo; English product copy, real screenshots, no developer-docs
  identity.

## Works

- **Structure graph tab (#238, [docs/contracts/code-graph-view.md](./docs/contracts/code-graph-view.md))**: `GET /api/code-graph`
  projects the active workspace's `CodeGraph` into nodes (each with its matrix cell id) and index edges, built once per
  generation and cached as JSON. The `structure-graph` review tab draws it as a virtualized node list with the
  `/api/impact` overlay (changed cells and distance, joined on the same cell id as the matrix) and an inspector that
  reads the loaded node. Not done: a 2D canvas layout, edge drawing, and the edit of the graph from the UI.
- **Structure matrix tab (#237)**: `GET /api/structure/matrix` runs the pinned `structure` bridge on the branch under
  review (or the active project), caches the result under the clean `HEAD` commit (a dirty checkout is analysed on every
  request), and maps a missing or old Structure to 422 `structure_not_installed` / `structure_unsupported_version`. The
  Structure tab renders that contract only. Not in the matrix yet: symbol names, changed or impacted cells, and tags, so
  those views are gone until the contract carries them.
- **Plugin marketplace (#228, [ADR-0060](./docs/decisions/ADR-0060-plugin-marketplace.md))**: the project's
  `.fluid/plugins.json` names a plain-file JSON catalog (`id`, `version`, `description`, `source`, SHA-256
  `checksum`). `fluid-server` fetches it, installs a manifest into `.fluid/plugins/<id>/` only after the checksum
  and id/version checks pass, and enables or disables it. `/plugins` lists, installs and toggles plugins with
  typed errors. Not done: the installed-app walkthrough, uninstall, auto-updates and publishing.
- **Review tabs are plugins (#227, [ADR-0059](./docs/decisions/ADR-0059-review-tab-plugins.md))**: `fluid-core`
  `plugins/review_tab/` defines the `ReviewTab` port and manifest; Changes, Structure (model analysis) and
  Session analysis are built-in tabs through it, and `.fluid/plugins/<dir>/plugin.json` adds project tabs that
  reuse a renderer kind. `GET /api/review/tabs` lists them with typed errors for refused manifests, and the
  review page renders its tab bar and `/review/:tab` from that list. Dogfood: the route test discovers a
  project plugin and a broken manifest; the installed-app walkthrough is still to do.
- **Review and decide from Changes (#206, approach-review option A)**: a task card shows its agent
  state (Running, Waiting for your answer, Run failed) without opening the dock, and its Review button
  follows the one task link (`/review/changes?task=…`, ADR-0056) used by a Review drop and the Home
  entries. Changes therefore opens on the task, with the "Reviewing #N" bar and the sticky decision
  bar: Comment, Merge into main or Open pull request, and Discard branch (#207–#209). Dogfood: the
  journey is covered from card state to decision in `apps/web/src/pages/review/journey.test.ts`; the
  manual installed-app walkthrough remains the release check.
- **Open pull request from the Changes decision bar (#209, ADR-0016 amendment)**: with a connected GitHub or GitLab
  account the main action pushes the task branch and creates the PR/MR (`POST /api/tasks/{key}/pull-request`); the task
  stays In Review and its panel shows the PR and checks (checks read for GitHub only). Forge errors show above the bar.
- **Back to now parks a task chat on Home** (`/api/chat/sessions/{id}/back-to-now`): a chat in a task's
  Chats list can be sent back to Now. Each parked, unarchived chat is a card under the task bar with one
  summary sentence (first sentence of its latest message, computed in `fluid-core/back_to_now.rs`), its status
  and task key; a running chat turns a beam around its card. Opening a card reopens the conversation in the
  dock; Archive hides the card and keeps the chat. Summaries are deterministic, not an LLM recap, and the dock
  itself has no Back to now button yet.
- `packages/contracts`: zod contracts for graph, tags, change briefs, language providers, MCP tools,
  tasks, edits, agents/narrative and session traces/graphs; 87 tests pass. Three task read tools share
  the task schemas.
- `packages/contracts/src/tasks.ts`: Task, draft/patch, provider manifests, brief schemas and query
  helpers; fixture `fixtures/contracts/tasks.json`.
- `crates/fluid-core`: pure types + matrix/impact/tag logic with unit tests; `tasks/` adds the Task
  model/store, `board.py`-compatible Markdown parse/serialize and brief extraction.
- `crates/fluid-core/src/plugins`: typed plugin contracts and registry — `AgentPort`, `NarrativePort`,
  `LanguagePlugin`, patch/checkpoint types and pure hunk application.
- Edit slice: `/api/edits/propose`, list/get/apply plus `/api/checkpoints` and restore; workspace
  traversal is rejected, `task` cannot apply, and every write checkpoints prior contents. zod
  contracts in `packages/contracts/src/edit.ts`.
- Agent/narrative plugins wired into the server: `fluid`, `fake`, `opencode`, `claude-code` behind
  `AgentPort`, plus `deterministic` and optional CLI LLM narrative behind `NarrativePort`. Routes are
  `/api/agents/*` and `/api/narrative/*`; zod contracts in `packages/contracts/src/agents.ts`.
- Agent command resolution also searches `~/.local/bin`, `~/.opencode/bin`, npm's global bin, `~/.npm-global/bin`,
  Volta and nvm, so the dock finds opencode, `claude-agent-acp` and `codex-acp` even when the macOS app is
  launched from Finder without shell-profile `PATH`.
- **The chat model selector lists the models of the selected provider** (#78): Claude offers opus,
  sonnet and haiku next to "default", which stays the initial choice. The chosen model is sent with
  the chat request and used for that run; "default" clears the saved override. The Claude list is the
  backend's known aliases, not discovered from the CLI.
- **The Ollama provider is gone** ([ADR-0054](./docs/decisions/ADR-0054-agents-through-acp.md)): Ollama is
  reached through an ACP agent (for example opencode) configured with an Ollama model.
- **All agents go through ACP** ([ADR-0054](./docs/decisions/ADR-0054-agents-through-acp.md), supersedes
  ADR-0026 and ADR-0042): `fluid` reads the provider selected in Settings → General and runs its ACP agent
  command (`opencode acp`, `claude-agent-acp`, `codex-acp`, `copilot --acp`, `dsh --profile acp`; a saved
  override wins) as one session in the active project root or task worktree. The dock shows each tool call
  and the answer's text as they stream, permissions are answered from the ADR-0040 table, and questions use
  ACP elicitation. The chat model is applied over ACP, else the provider's saved `model_choices`. `fake` is
  the test double. Known gaps: no sub-agent nesting over ACP; worktree confinement holds only for agents that
  use the ACP file methods; `auth_required` is not handled; only opencode was exercised for real, while
  Claude, Codex, Copilot and DSH are unverified and the DSH command is unconfirmed.
- **Start Work is a real agent handoff** ([ADR-0029](./docs/decisions/ADR-0029-start-work-task-worktree.md)):
  the Tasks board creates or reuses a per-task git worktree under `.fluid-coding/worktrees/`, runs the
  Fluid Agent from Settings on the deterministic brief, opens the recorded conversation in the dock,
  and scopes patch apply/checkpoint restore to that worktree. The dirty main checkout is untouched.
  The run uses `auto` trust: in that worktree only, the agent edits files, runs the brief's checks and
  commits on the task branch ([ADR-0040](./docs/decisions/ADR-0040-agents-edit-task-worktree.md)). The dock
  and intake stay read-only. A worktree diff in Review is a follow-up.
- **Drag a card to a column to run its action** (#98): dropping a card on Doing starts work (same
  start flow), on Review opens its worktree in Changes (nothing when the task has no worktree), on Done
  merges its branch (local, in review) or its open PR/MR (GitHub/GitLab). Refusals and forge errors show
  in a bottom-right notification, and the board refreshes after every action. Done cards offer Archive
  and Trash; Trash confirms then archives, since there is no permanent delete yet. The → button runs the
  same action. `POST /api/tasks/{key}/drop`, decided by `fluid_core::drop_action`.
- **Decision bar on Review** (#208): when the review target is a task, a sticky bar offers Comment (sends it
  to the task's agent), Merge into main and Discard branch (confirmed; removes the worktree and branch and
  archives the task). Merge is disabled with "Nothing to merge: no file changed" when the diff is empty. A
  merge refused because main has uncommitted files returns `409 {code: "main_dirty", files}`; the bar
  lists them above itself with Retry and the task stays In Review. Discard is `POST /api/tasks/{key}/discard`.
- **Review a branch from the topbar** ([ADR-0043](./docs/decisions/ADR-0043-review-target-branch.md)):
  the topbar selector picks the main checkout, a task worktree or a branch; the views then read that
  checkout and its committed changes against `main`. A local task whose agent run finished moves to
  In Review, and its card offers "Review"; its detail panel adds "Review changes" and "Analyse run".
  All three scope the views to the task worktree, and the analysis canvas shows only that task's
  recorded conversations. Switching back to the main checkout restores the full session list.
  GitHub/GitLab tasks get a draft PR/MR from the agent; the board reads draft as In Progress and
  ready as In Review.
- **Delete a local branch from the branch selector** (#80): each branch row in the topbar selector has
  a Delete action. Removal runs in Rust: `POST /api/branches/delete` force-removes the
  branch's worktree, then the local branch; `GET /api/branches/delete-preview` lists uncommitted files
  and unmerged commits for the confirmation. The base branch and the main checkout's branch are refused
  (409) and the selector shows the reason. The remote is never touched. The General setting "Do you want
  to confirm each time" (on by default) gates a permanent-delete dialog that informs but never blocks.
- **Now chat proposes a set of linked issues** (#99): the intake reply can carry several issues, linked
  without a parent or attached to a parent in the set. The agent edits the set each round; the user sees
  all of it and creates it on the local board only after confirming. Forge creation of a set is next.
- **Task intake** ([ADR-0035](./docs/decisions/ADR-0035-task-intake-chat.md),
  [ADR-0045](./docs/decisions/ADR-0045-streamed-task-intake.md)): the Board's create form and Now have
  an "Explain with the agent" chat. `POST /api/tasks/intake` starts a durable background run and
  returns its conversation id; Now shows its streamed text, tool calls and breadcrumbs while it works,
  then `GET /api/tasks/intake/{id}` returns the parsed draft issue with sub-tasks. The user reviews it
  before the normal `POST /api/tasks` creates it. Intake conversations appear in dock history but are
  still propose-only, with no shared active conversation.
- **GitHub tasks show their linked pull requests and CI checks** (#95): the task panel lists the
  requests from the task's branch or with a `Closes/Fixes/Resolves #N` body, each with its state and
  aggregated checks (success, failure, pending, or an explicit "no checks"). `GET
  /api/tasks/{key}/pull-requests` reads it on demand; a failed forge read is a visible error in the
  panel. GitLab merge requests are not read yet.
- Language plugins wired into `fluid-core` and served through `/api/languages/plugins` and
  `/api/languages/query`: TypeScript, JavaScript, Java and Pharo Tonel; live Pharo remains a later
  adapter with the same trait.
- `crates/fluid-server`: axum app with health, matrix, impact, tags and `/api/tasks*` routes
  (list, create, get/patch, providers, brief, `local.md`).
- **Board issue creation routes to the connected forge** ([ADR-0023](./docs/decisions/ADR-0023-forge-issue-creation.md)):
  `POST /api/tasks` defaults to `source: auto`, posting a real GitHub/GitLab issue for the active repo
  when an account is connected, and falling back to the local kanban otherwise. Explicit targets and
  a typed missing-connection error keep the routing predictable; the Board shows where the issue landed.
- Creating, applying or activating a project now replaces the task board from that project's
  `.claude/issues`; the demo fallback keeps its fixture board. Startup tasks no longer leak into
  another project's Board.
- GitHub and GitLab OAuth device flows keep tokens server-side and load the active repository's open
  issues into the normalized task board when that provider is configured. The public OAuth client ids
  are bundled ([ADR-0019](./docs/decisions/ADR-0019-bundled-forge-client-ids.md)), so the sign-in
  buttons work without environment variables; `FLUID_*` variables remain optional overrides. Remote
  issues are read-only for updates and status moves; creation is covered by ADR-0023. GitHub pull
  requests are excluded.
- Forge secrets live under `~/.fluid-coding/forge` by default, outside every checkout
  ([ADR-0021](./docs/decisions/ADR-0021-forge-home-outside-workspace.md)).
- GitHub Cloud issue sync uses `https://api.github.com` verbatim; the Enterprise `/api/v3` suffix is
  only appended to an explicitly configured instance. `/api/tasks` loads `badetitou/Model` again.
- The macOS shell hands external `http:`, `https:` and `vscode:` links to the OS launcher, so
  verification URLs, task links and "Open in VS Code" work from the embedded WKWebView
  ([ADR-0020](./docs/decisions/ADR-0020-native-shell-external-links.md)).
- The macOS window fuses the web topbar with the native title bar: hidden transparent title,
  full-size content view, an AppKit drag strip because WKWebView ignores `-webkit-app-region`,
  and a `data-shell="mac"` CSS safe area that leaves the browser topbar unchanged
  ([ADR-0025](./docs/decisions/ADR-0025-macos-unified-titlebar.md)). The topbar now spans
  the full width with the title beside the lights, the rail starts below it, and the
  drag strip still spans the band while letting published control rects stay clickable.
- `crates/fluid-wasm`: facade over `fluid-core`.
- `crates/fluid-cli`: local executable with embedded web assets, loopback-only binding, port fallback
  and typed errors. On macOS it opens a native WKWebView window; `--no-open`/`--print-url` stay
  headless and non-macOS keeps the browser fallback. Closing the window shuts the server down.
  `scripts/build-app.sh` builds `dist/fluid-coding.app`; `scripts/install-local.sh` installs to
  `~/Applications` by default.
- **Real projects**: `crates/fluid-index` scans configured repos with the built-in language plugins,
  reads `.claude/issues/*.md`, `.fluid/tags/*.json` and `git status`, and `AppState` uses it instead of
  fixtures whenever a project is configured. `GET /api/health` exposes `dataSource`, counts and indexer
  warnings; the status bar expands those server facts, links to Changes/Tags/Tasks/setup and can
  reload the workspace. Demo mode says there is no server instead of printing invented stats.
- **Home model health is resolved from the server**: `/api/now` now carries a compact projection of
  the cached Model analysis (cycles, impacted cells, engine warnings) next to the index/task-parse
  warnings, with one shared zod/Rust contract and fixture. The card no longer says "cycle analysis
  not available yet"; the full analysis stays on Structure.
- **First-run setup**: `/setup` guided form or chat, validated against shared zod/Rust contracts. A
  GitHub URL with `kind: pharo` proposes a remote-only project: metadata root only, no clone/Tonel
  scan, `pharo-live` with explicit `network:out`/`process:spawn`, and typed errors for invalid URL,
  missing Node/PLexus or refused permission.
  Apply writes `.fluid-coding/project.json` and activates it; nothing is written before explicit
  Apply, and hallucinated plugin ids are dropped.
- `assets/logo.svg`, `assets/fluid-coding.icns` and the web favicon: fluid geometry with teal/violet
  coding accents.
- Private GitHub repository `badetitou/fluid-coding` pushed; `.github/workflows/release.yml` builds
  a macOS arm64 `.app` on `v*` tags, smoke-tests it and publishes a prerelease with checksums. The
  first tagged run is green and the release assets are uploaded.
- `apps/web`: shell, routes, map, Changes, Tags, Settings (including Agents) and a Tasks board with four
  columns, filters, create form and brief detail. Typed client validates Rust JSON with zod;
  `VITE_API_MODE=server` proxies `/api` to the Rust server.
- The navigation rail keeps Settings as a bottom gear action and can be persisted on the left or
  right from General settings. Its destinations use distinct semantic SVG glyphs (home, structure
  tree, diff file, tag, checklist, gear) instead of abstract shapes, while the rail
  stays 36px wide with tooltips and accessible labels. General settings persist under the user's
  fluid home (`~/.fluid-coding/general-settings.json`), so saving works in the installed macOS app
  launched from Finder ([ADR-0022](./docs/decisions/ADR-0022-general-settings-home.md)).
- General settings apply as soon as they change: theme, rail position, provider, command overrides
  and trace toggles update the UI and the Agent dock immediately, then persist through one debounced,
  serialized write. There is no Save button; failures surface inline.
- The Settings header pill is honest about connectivity: it follows `/api/health` for the reported
  dataSource, a pending check or an error, and says `demo fixtures` in local mock mode instead of
  inferring `server connected` from build mode. The Project tab shows its read errors in an alert;
  `docs/settings.md` now matches the autosave-only General panel, rail/tracing toggles and the
  read-only project configured through `/setup`.
- The project name in the top bar opens a scrollable switcher for configured projects, with a direct
  path to create another project through setup. A small GitHub/GitLab logo next to it opens the active
  repo on its platform, using the sanitized git `origin`.
- Opening the macOS app without an explicit workspace now shows a dedicated welcome window with
  recent local projects and a create-project action; `fluid .` still opens the requested checkout
  directly. The recent-project index lives at `~/.fluid-coding/projects.json` as designed.
- Full editing UI: persistent agent dock, patch review/apply, checkpoint restore, and a separate
  narrative panel. The web app no longer has a Code page (removed in #229); the Monaco editor components and
  the `/api` file and provider endpoints remain but are not routed. Initial JS
  is 147.7 KiB gzip; both chat fields and the analysis canvas are non-initial chunks.
- **Changes has a List/Tree toggle** (#102, [ADR-0049](./docs/decisions/ADR-0049-changes-tree-view.md)):
  the tree is shaped in pure `fluid-core` (folders with changes only, collapsed single-child chains)
  and returned with the flat diffs in one `/api/changes` response. The choice is a machine-level
  General setting (`changesViewMode`, `list` by default), editable from the page or Settings, and it
  survives reload/restart. Empty state and ellipsized long paths work in both modes.
- The agent dock now behaves like an IDE chat: Ask/Edit/Review modes, repository context, issue and
  agent controls, prompt starters, conversation history, keyboard submit, and a dedicated Changes
  tab for patch review and reversible checkpoints. The unified diff scrolls as one block (no
  per-line scrollbars) with a Scroll/Wrap layout toggle. The panel is resizable by dragging its left divider (320–720 px, arrows and
  double-click-to-reset included); the width is remembered in browser-local shell state. The top bar
  toggles the dock with a small icon-only button. The composer is a compact terminal-style bar
  (`›` prompt, `Enter` to send, `Shift+Enter` for a newline) with chip selects for trust
  (`task`/`ask`/`auto`), provider and discovered model, all backed by the same machine-level
  General settings; the unimplemented `@`/`/` hints are gone.
- The Home task bar and the dock now share the same chat field
  ([ADR-0038](./docs/decisions/ADR-0038-shared-chat-field.md)): `›` prompt line, textarea,
  context popover and mode/provider/model chips from one `ChatField` component. Provider and
  model edits go to the same machine-level General settings from either field. The gear and its issue
  field are gone: a run targets `now.currentTask.key`, or `chat` when no task is active. Home keeps its own
  intake reducer, short transcript, ⌘ Enter shortcut and draft card; it has no tabs, history or
  **New conversation** control. Mode and context chips stay visible but disabled there because the
  intake endpoint always proposes a draft with no attached files.
- Chat history is durable per project in `.fluid-coding/sessions/`: successful runs append atomic
  JSON records, and the dock can list, reopen, rename, and delete conversations across restarts.
- **Linked chats open from the task detail** (#131): each chat in `TaskChats` is a button labelled with
  its title; clicking it sends an explicit, typed `fluid:conversation-handoff` event, buffered like
  `takePendingTaskWork` until the lazy dock mounts. The dock selects Chat and calls the same
  `openSession(id)` as History (running turns keep being polled), so a following message continues that
  conversation with its recorded `taskKey`. This is a user-triggered handoff, not a shared active state
  between Now and the dock: no work is announced, no status or file changes, and the read errors stay
  visible in the panel and the dock.
- **Structure CLI bridge (#234, [ADR-0061](./docs/decisions/ADR-0061-structure-binary-bridge.md))**: `fluid-index`
  runs `structure analyze . -o <tmp>/matrix.json` in the reviewed worktree behind a 30 s timeout, probes a
  pinned minimum version `0.3.5`, validates the serde matrix and exposes typed `structure_*` errors for a
  missing binary, an old version, a non-zero exit, invalid JSON and a timeout. It is not wired to HTTP yet;
  tests use scripted fake binaries.
- **Structure matrix contract (#235)**: the canonical serde types now live in `fluid-core`
  (`StructureMatrix`, `StructureCell`, `StructureMatrixStats`), validate cell identity `layer:domain`,
  stable layer/domain/cell order, non-empty cells and file totals, and read both `symbols` and
  Structure's raw `size`. A shared fixture under `fixtures/contracts/` is tested by Rust and TypeScript;
  `pnpm contracts:gen` generates `packages/contracts/src/generated/` with `ts-rs`, and CI rejects drift.
  The HTTP route and UI consumption are in #237 (see Works).
- **Structure Analysis shows a signed delta** ([ADR-0039](./docs/decisions/ADR-0039-analysis-delta-baseline.md)):
  `/api/model/analysis` now compares cycles, self-calls, isolated entities, entities and relations
  with the target branch of the current branch's open PR/MR, falling back to `HEAD` and to an
  explicit "no baseline" when git or the forge cannot be read. The baseline tree is exported with
  `git archive` and indexed by the same engine, cached per generation; the client only formats the
  counters.
- **Session analysis page** ([ADR-0028](./docs/decisions/ADR-0028-session-analysis-rendering.md)):
  Agents opens a dedicated lazy `/analysis` route for one session or a multi-selection. React Flow 13
  renders the Rust-built graph with zoom/pan/node drag, tool calls aggregated into one intensity-coded
  arrow per segment, expandable subagent groups with breadcrumbs, and an inspector. Its 85.7 KiB gzip
  chunk is non-initial; the full gate passes with initial JS at 148.5 KiB.
- **Session analysis reads the chat transcript** ([ADR-0046](./docs/decisions/ADR-0046-analysis-from-transcript.md)):
  a conversation with no matching telemetry is drawn from its stored turns: one turn node, tool-call
  batches and a group per sub-agent with its own calls. Calls made after a sub-agent returns stay
  with the turn, expanded batches show their tool rows above the batch, and breadcrumbs stay on one line.
- **Pair another device** ([ADR-0049](./docs/decisions/ADR-0049-device-pairing.md)): the status bar's
  "Pair other device" opens a QR code for an opt-in HTTPS listener on the computer's private LAN
  address (self-signed in-memory certificate, one-time 5-minute token in the URL fragment, then an
  `HttpOnly` device cookie). The phone gets the same UI with a bottom tab bar and a full-height dock
  sheet. Pairing management stays loopback-only; Stop pairing signs every device out. Sessions and the
  certificate live in memory: a restart pairs again. Verified with curl over real TLS (HTTP/2) and in
  the in-app browser; not yet tried on a physical phone.
- **Analysis canvas is a linked tree** ([ADR-0048](./docs/decisions/ADR-0048-analysis-tree-layout.md)):
  every node has an edge from its parent (calls on aggregated edges into their batch), a sub-agent
  box holds its whole subtree and moves with it, open batches keep their rows and show up to 200
  calls, and a Down/Right toggle lays the tree out either way with matching edge handles.
- **Every run is traced** ([ADR-0047](./docs/decisions/ADR-0047-every-run-traced.md)): runs carry
  `fluid.conversation.id` as an OTLP resource attribute, `opencode run` runs `--standalone` and
  `ollama run` runs `--verbose` when tracing is on, and the server records one timed run span per
  background run. Claude shows model calls, tools and nested sub-agents with tokens; opencode the
  same with child sessions nested; Ollama each turn's duration, usage and failure.
- **Local GenAI traces** ([ADR-0027](./docs/decisions/ADR-0027-genai-trace-model.md)): the server accepts
  OTLP/HTTP JSON on loopback only, normalizes a pinned GenAI semantic-convention subset into
  `.fluid-coding/traces/*.jsonl`, injects the endpoint into spawned provider CLIs, and serves
  `GET /api/session-analysis` in one batched request. Prompts and tool payloads stay off unless
  `captureGenAiContent` is enabled in Settings → General.
- **opencode runs show live in session analysis**: opencode ignores the injected trace parent and
  exports its own Effect spans, so a run now announces its session id as soon as it exists
  (`AgentEvent::Session`, stored on the pending turn) and analysis matches spans by it. The provider
  adapter (`telemetry/normalize.rs`) keeps only `Tool.execute` (tool calls) and `SessionStep.attempt`
  (turns), drops the internal spans, and tags MCP calls with their server; the graph draws one
  `mcpServer` node per server with an aggregated edge from the turn. Runs started before this change
  have no recorded session id and stay empty.
- Rust modules split to ≤300 lines for `tasks/`, `server/` and `session_graph/`; full Rust gate passes.
- Demo reels in `demo/` are built from real app screenshots by `scripts/make-demo-videos.sh`; task
  [local:1](./.claude/issues/1-demo-videos.md) is done.

## Next

1. Publish the Astro/MDX showcase site from `site/` to the public `badetitou/fluid-coding-site`
   Pages repo (the private repo's plan cannot host Pages), with docs, demo videos and a **Test me**
   button.
2. Verify the installed `.app` in server mode and harden the typed web client against Rust.
3. Dogfood session analysis with a real opencode/Claude CLI run: confirm OTLP correlation, tool-batch
   aggregation, subagent groups and the 60 fps / 10k-span budgets; record measured numbers in the
   PR.
4. Add retroactive trace import from `opencode.db` / Claude `.jsonl` behind the same core model.
5. Persist local tasks to `.claude/issues/*.md`; POST/PATCH currently update the in-memory store only.
6. Add forge pagination/cache, GitLab token refresh, GitHub sub-issues/Projects and GitLab work
   items/boards/milestones. Open issue snapshots now work for both providers.
7. Add benchmark harness for matrix/impact; keep the bundle-size gate.
8. Start P0 in the fluid repo: publishable contracts package, then engine ports.

## Blockers

- Session analysis only sees runs emitted after tracing was enabled; older sessions show an explicit
  "trace non disponible" state until retroactive import lands.
- GenAI semantic conventions are still Development status; provider span variants are normalized by
  the pinned adapter subset and need real-CLI verification.
- P0 in `../fluid` requires a branch/PR; not started.
- SymbolLinker (Structure ids ↔ Model SCIP keys) still needs a real-repo spike.
- GitLab access-token refresh is not persisted; reconnection is needed after expiration.
- Live Pharo: runs in a `pharo` project declare the PLexus `pharo` MCP server in ACP `session/new`
  (ADR-0057); `pharo-live` observed state in `/api/languages/plugins` and the Agents screen, and an
  opencode dogfood run, are still to do.

- **#239 is blocked upstream for its code steps.** Structure's `analyze` output has cell sizes but no
  symbol membership, so `/api/impact` cannot yet take its cells from Structure, and the installed
  `structure` binary has no `--version`, so the pinned probe refuses it (`/api/structure/matrix` → 422 here).
  Until ADR-0062 is accepted and Structure emits membership (M1), `/api/impact` keeps the directory-bucket
  and `.fluid/matrix.json` classifier, a known double source.

## Decisions

- [ADR-0062](./docs/decisions/ADR-0062-structure-sole-cell-classifier.md) (proposed, amends ADR-0033): Structure
  is the only cell classifier; `.fluid/matrix.json` is demoted and then removed; the impact cells follow the
  migration plan M0–M5.
- [ADR-0061](./docs/decisions/ADR-0061-structure-binary-bridge.md): Structure runs behind a pinned-version
  subprocess bridge in `fluid-index`, with typed errors and a bounded analysis.
- [ADR-0051](./docs/decisions/ADR-0051-intake-questions-in-contract.md): task intake asks questions
  in its reply contract, so Now and the Board render the same graphical answers for every provider.
- [ADR-0039](./docs/decisions/ADR-0039-analysis-delta-baseline.md): the Analysis delta compares the
  change with its PR/MR target branch, or `HEAD` when unknown, never with invented counts.
- [ADR-0045](./docs/decisions/ADR-0045-streamed-task-intake.md): task intake runs durably in the
  background; Now and the dock share the polling hook and activity renderer, not an active conversation.
  Opening a stored conversation is an explicit user handoff, never shared state.
- [ADR-0038](./docs/decisions/ADR-0038-shared-chat-field.md): Home and the dock share one chat field
  and provider/model selection, but keep independent intake and agent flows; an explicit handoff opens
  a conversation in the dock without giving Home a shared active id.
- [ADR-0029](./docs/decisions/ADR-0029-start-work-task-worktree.md): Start Work runs the configured
  agent in an isolated per-task worktree, never over the dirty main checkout.
- [ADR-0026](./docs/decisions/ADR-0026-ollama-provider.md): Ollama is a selectable local LLM provider;
  its default command is plain text, not JSON.
- [ADR-0027](./docs/decisions/ADR-0027-genai-trace-model.md): local loopback OTLP traces, pinned GenAI
  semconv subset and a pure `fluid-core` graph builder; content capture is opt-in.
- [ADR-0028](./docs/decisions/ADR-0028-session-analysis-rendering.md): session analysis is a lazy React
  Flow canvas with Rust-computed layout, not a new primary nav item.
- [ADR-0012](./docs/decisions/ADR-0012-poc-scope.md): first POC includes editing, adapters,
  Monaco/LSP, more providers and optional LLM narrative.
- [ADR-0019](./docs/decisions/ADR-0019-bundled-forge-client-ids.md): bundled public OAuth client ids
  so forge sign-in needs no environment variable.
- [ADR-0020](./docs/decisions/ADR-0020-native-shell-external-links.md): the native shell hands
  external links to the OS launcher.
- [ADR-0025](./docs/decisions/ADR-0025-macos-unified-titlebar.md): the web topbar shares the macOS
  title bar band; an AppKit strip restores window dragging under WKWebView.
- [ADR-0021](./docs/decisions/ADR-0021-forge-home-outside-workspace.md): forge secrets live in the
  user's fluid home, not in the workspace.
- [ADR-0011](./docs/decisions/ADR-0011-task-tracking.md): normalized Task domain; local writes now,
  forge adapters later.
- [ADR-0023](./docs/decisions/ADR-0023-forge-issue-creation.md): Board creation goes to the connected
  forge, otherwise to the local kanban; GitLab device scope becomes `api`.
- [ADR-0010](./docs/decisions/ADR-0010-rust-core-wasm.md): Rust backend, WASM core, FAF budgets.
- [ADR-0058](./docs/decisions/ADR-0058-trust-modes-task-ask-auto.md): trust modes are `task` (default,
  issue intake, no patches) · `ask` (former `edit`) · `auto`; legacy `propose`/`edit` are refused by name.
- [ADR-0007](./docs/decisions/ADR-0007-change-brief-trust.md): default trust mode was `propose`
  (superseded on names by ADR-0058); `ask`/`auto` are explicit and always checkpoint.
- Structure workbench; map is home, the cell inspector shows its symbols and tags.
- MCP tools first; opencode and Claude Code adapters are POC plugins behind one `AgentPort`.
- Tags and views are code in `.fluid/`.
- fluid-coding is a second shell on the extracted `@badetitou/fluid-*` platform.
