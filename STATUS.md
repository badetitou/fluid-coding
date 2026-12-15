# Status

Updated: 2026-12-04. The reset ([ADR-0063](./docs/decisions/ADR-0063-reset-foundations.md),
[ADR-0064](./docs/decisions/ADR-0064-kernel-ports.md)) is built and merged on `main`: R1 to R4h
(#247 to #273), the R0 docs (#279) and two follow-ups (#276, #277). The design is in [docs/architecture.md](./docs/architecture.md).

## What works

By port. Every plugin is a manifest in one registry; `GET /api/plugins` lists what is installed, bound or
refused.

- **Workspace**: `workspace:git` is the one git runner (argv only, typed errors, a tracing span per call).
  Diffs, worktrees, branches, merge and push go through it.
- **Analysis**: `model` (status, cycles, degrees, unused) and `structure` (matrix, graph, impact) run
  in-process on one `badetitou/model` 0.12 `Model`, with Structure 0.6 as a library. Installed `process`
  plugins (JSON-RPC over stdio) and `wasm` plugins (wasmtime) serve `GET /api/analysis/{id}/{result}`.
  Reference plugins: `crates/fluid-server/fixtures/process/`, `fixtures/wasm/ref-analysis/`.
- **View**: the review tabs are View plugins bound to an analysis result: `changes`, `analysis`,
  `structure-matrix`, `structure-graph`. Any other result is drawn by the `plugin-result` renderer
  (metrics, table, tree). Every tab renders in one shell (`components/view/ViewShell.tsx`): no in-page
  title, an optional summary line and actions, an optional toolbar, and the switches a view declares:
  inline in the header while they are few, in a "View options" dropdown once there are more than three
  (see `docs/design/review-view-shell.md`).
- **Agent**: ACP only. `opencode`, `claude-code` and `codex` are built-in manifests, `fake` is the test
  double, an installed `process` agent binds to the same adapter. General settings hold a default agent.
  A chat attachment is a reference to a file outside the project: the macOS shell resolves the path from
  its file panel, a drop or a Finder paste, and the server reports each file's status (ADR-0049, ADR-0069).
- **Forge**: `forge:github` and `forge:gitlab` implement `ForgePort`; accounts and tokens stay in the
  kernel. An installed `process` Forge binds and answers calls; #276 lets an account choose it.
- **Tools**: MCP stdio servers declared in ACP `session/new`; PLexus (`pharo`) is the built-in one, enabled
  for Pharo projects.
- **Task workflow**: chat intake, Board (local, GitHub, GitLab), sub-task nesting, Start Work in a per-task
  worktree, autowork, Changes review with Merge, Pull request and Discard, drag-to-column actions.
- **Closed-issue cleanup** (#391): closing a forge issue removes its worktree and merged local branch when the
  General setting `cleanupClosedIssueBranches` is on (default). An unmerged branch, a dirty worktree or a refused
  branch is kept and the reason is shown; remote branches are never touched.
- **Review progress** (ADR-0065, #286): `GET` and `PUT /api/review/state` keep the reviewer's `viewed` and
  `skimmed` marks per (project, repo, base, branch) in `.fluid-coding/reviews/<key>.json`, tied to a sha256
  of each file; an edited file reads `changed`. Roll-ups per Structure cell and layer. No UI yet.
- **Architectural map** (ADR-0081): the `tags.map` result of the built-in `tags` analysis, served at
  `POST /api/analysis/tags/map`, drawn as the `architectural-map` review tab (a View, ADR-0081 point 8; `/map`
  redirects to it). Entities as nested boxes (crates,
  directories, files, types, functions), relations lifted to the drawn level with their weights summed on the
  server, the current diff as change counts, and "Group by containment" or "Group by tag". Tags come through the
  `TagSource` trait; only a temporary `CrateTagSource` (the crate tag) is wired until the tag service lands.
  Cytoscape.js is a lazy chunk. Only Rust crates are recognised as roots; the side panel is a placeholder for
  the Inspector (#322).
- **Tags** (ADR-0070): a project service, not a port. Concepts, tags, rules (crate, path glob, name regex, kind,
  relation), manual assignments and exclusions live in `.fluid/tags.json`; `fluid-core::tags` resolves them
  over the Model's entities (manual > rules > provided, inheritance down the parent chain). An Analysis plugin
  provides tags through `tags.provide` and opts in to reading them with `consumes: ["tags"]`. The Tags page
  (More > Tags) edits a working copy and saves it whole; counts and conflicts come from `GET /api/tags/report`.
  Not done: no plugin reads tags yet (no map or inspector badge), no entity tree in the preview, and the page
  has not been looked at in a browser.
- **Removed, to rethink**: the built-in Change Shape, Blast Radius and Linked tests plugins (ADR-0066 #291, #294,
  #290), their analyses and their review tabs, were removed because their results were wrong. The `groups`,
  `table` and `annotations` shapes and the plugin contract stay.
- **AI review** (ADR-0066, #319): built-in on-demand analysis `ai-review.findings`. The review tab "AI review"
  is idle until "Run AI review"; a bounded diff (secret-looking files left out) goes to the default agent,
  which runs in an empty scratch directory with an allowlisted environment and is refused
  (`agent_not_confinable`) unless it has a mode that asks fluid first (Claude Code yes, opencode no). Its JSON
  answer is parsed, grounded in the diff hunks, deduplicated and capped in `fluid-core` before it reaches the
  Finding Ledger. Typed errors, one run per project, cancelable, loopback-only. Not a sandbox: the agent's own
  tools are not path-checked. Tested with a scripted agent only; no real agent has run it.
- **Marketplace**: a plain-file catalog, checksum-verified installs into `.fluid/plugins/`, enable and
  disable. The page also lists the built-in plugins by port; each can be switched off per project (the
  Workspace port is required), recorded in `.fluid/plugins.json`. Per-plugin options live in the same
  file; the Structure `showAllNodes` choice is read and updated through `/api/plugins/settings`, from the Structure graph
  toolbar or the Plugins page. When on,
  the Structure graph holds every node and edge (`capped: false`); when off, the default caps apply
  (`capped` says when they cut the graph).
- **AI review page** (`/ai-review`): a stage item of its own, with a list of AI views in the same tab bar as Review
  (`components/view/ViewTabsBar.tsx`, shadcn Tabs). Session analysis is its first view; it left the review bar.
  The list is a web constant (`pages/aiReview/aiViews.ts`), not yet a server port; `/review/analysis` and `/analysis`
  redirect there.
- **Session analysis** from loopback OTLP traces or the chat transcript; device pairing by QR code; the
  macOS shell (WKWebView) and the web shell with six themes.
- **Run timeline mapper** (#415, ADR-0086): `fluid-core` maps a `SessionTrace` to the coding-agent-timeline data v2
  (`session_graph::cat_dataset`, `docs/contracts/cat-timeline.md`). Served by `GET /api/session-analysis/timeline?ids=` (#416; `no_spans`, `no_timing`, `out_of_range` as 422) with `fetchTimelineDataset`; the Run timeline is now drawn by coding-agent-timeline's viewer (#417: lazy `/viewer` chunk, `useLiveTimeline` polling, the native page and its `TimelinePlot`/model removed).

## Removed by the reset

fluid's own `CodeGraph` and language providers, `matrix_spec` and `.fluid/matrix.json`, `fluid-core`'s impact
engine, the Structure subprocess bridge, the old tags (back as ADR-0070), teams and team runs, narrative and the in-house LLM layer, the
"Fluid Agent" dispatcher, Miller columns, `fluid-wasm` and `fluid-mcp`, the Pharo live plugin.
A removed feature comes back only through a new ADR on the kernel ports.

## Open

Known gaps and follow-ups from the R1 to R4h pull requests.

- **Forge**: a process Forge offers no `issue_task`, so it lists no Board cards (#276 out of scope);
  `repository_slug` is matched on `config.host`; GitLab has no linked requests or native sub-issues.
- **View**: third-party renderer code does not exist; a View bound to a non-built-in result is drawn
  by `plugin-result`. Mock mode (`pnpm dev` without a server) has no plugin tabs.
- **Analysis**: no MCP exposure of Model or analysis results, and no fluid MCP server (the Tools port only
  declares servers). Structure impact seeds exclude untracked files and stop at three hops. SCIP is off
  unless `FLUID_MODEL_SCIP` is set.
- **Snapshot cache**: the Model snapshot is rewritten for each Model revision and keyed by server run, so
  nothing survives a restart; the newest 2 files are kept, older runs are pruned after 60 s. On non-unix
  only the direct child of a process plugin is killed.
- **Registry**: a snapshot, so a hand-edited manifest shows up at the next rebuild or restart.
- **Agents**: only opencode was exercised for real. Claude Code and Codex are unverified; Copilot and
  DeepSeek Harness have no agent manifest and read as no default. No sub-agent nesting over ACP;
  `auth_required` is not handled.
- **WASM**: Analysis only. Forge, View and Tools stay process or native; no WASI, no component model, no
  plugin SDK crate; the web host for `wasm` is undefined. wasmtime added 5.9 MB (+31%) to the release
  server binary.
- **"Fluid Agent" in the UI**: the dock header, intake label, Start Work tooltip and some settings and
  test labels still say "Fluid Agent" although the dispatcher is gone.
- **Team leftovers**: ADR-0055 is cited by comments and a test double (`run_span.rs`, `fake_agent.py`,
  `styles.css`, `activityModel.ts`) for a feature that was removed.
- **Oversized modules** (limit 300 lines): `chat_sessions.rs` (839), `routes/agents.rs` (629),
  `fluid-core/sessions.rs`, `plugins/agent.rs`, `agents/mod.rs`, `tasks/github_issues.rs`,
  `tasks/pull_requests.rs`, `settings/model/general.rs`, `projects/validate.rs`, `structure_view.rs`,
  `tasks/local.rs`, `model_index.rs`, `forge/devices.rs`, `session_graph/layout.rs`.
- **Flaky tests, history**: `task_fix_conflict` raced the background run's cleanup (fixed in #264, no retry);
  `task_local` and `tool_servers` flaked once in a parallel run (R4d). Runs since then (`cargo test -p
  fluid-server` three or four times in a row, R4f to R4h) passed. Watch for a new flake.
- **Docs**: the design specs for Home, the Board and the workflow audit describe the pre-reset UI; they carry a
  "Historical" banner.
- **Not verified by hand**: the R1 to R4h pull requests were checked by tests, the build and scripted curl
  runs against a built server. The installed `.app` walkthrough, pairing on a physical phone and a real
  Claude or Codex run are still to do. The narrow-window Pair dialog and `/pair` layouts were checked by
  hand in the web shell at 320px and at a phone-sized viewport (#384).
- GitLab token refresh is not persisted; local task writes, forge pagination and retroactive trace import
  from `opencode.db` or Claude `.jsonl` are not done.

## Next

1. Walk the installed `.app` through the whole loop: intake, Start Work, review, merge.
2. Give a process Forge `issue_task`, so an installed forge provider can feed the Board.
3. Rename the remaining "Fluid Agent" labels and remove the ADR-0055 leftovers.
4. Split the oversized modules, starting with `chat_sessions.rs` and `routes/agents.rs`.
5. Decide on exposing Model and analysis results to agents over MCP (a new ADR on the Tools port).
6. Verify Claude Code and Codex over ACP; add manifests for the agents that have none.
7. Publish the showcase site from `site/` to the public Pages repo.

## Blockers

- Structure and Model are separate release trains; a breaking change is absorbed in one adapter module per
  library (`fluid-index`).
- GenAI semantic conventions are still in Development status; provider span variants are normalized by a
  pinned adapter subset and need real-CLI checks.
