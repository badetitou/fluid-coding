# Status

Updated: 2026-11-25

## Now

- Design locked: Structure workbench, MCP + opencode + Claude Code through one `AgentPort`,
  `.fluid/` tags, extracted fluid platform.
- **First POC scope is the full loop, not a read-only viewer** ([ADR-0012](./docs/decisions/ADR-0012-poc-scope.md)):
  chat patch proposals + checkpoints, real agent adapters, Monaco/LSP with “Open in VS Code” escape
  hatch, TS/JS + Java + Pharo providers, and optional LLM narrative.
- **Rust-first backend with a WASM-compatible pure core. FAF.** All extensions are typed plugins:
  agent, language, narrative and editor ports defined in `fluid-core`.
- **Task tracking decision adopted ([ADR-0011](./docs/decisions/ADR-0011-task-tracking.md)): one
  normalized Task domain for local, GitHub and GitLab workflows; local writes only.**
- Local installable app delivered: embedded web in a Rust binary, macOS `.app`, local install script
  and a fluid-derived logo. Dogfood target is the installed app, not only `pnpm dev`.
- **Private prerelease**: `v0.1.0-alpha.3`, arm64 `.app` archive plus `SHA256SUMS.txt`. It opens a
  native macOS window (WKWebView), no longer a browser, and loads a configured project from real
  files. It adds setup anchored on the current project, six themes (including fluid's `badetitou`),
  macOS Edit shortcuts, a static Rust provider, connected forge accounts/review, and a bridge to
  `badetitou/model` for language metadata and architecture analysis. There is no Apple Intel build.
- Release bundles are re-signed after assembly and verified in CI. The first archive failed on macOS
  with “application is damaged”: the cargo binary's linker signature had no resource seal. Testers
  clear the browser quarantine once with `xattr -cr /Applications/fluid-coding.app`.
- Showcase vitrine live at https://badetitou.github.io/fluid-coding-site/ from the public
  `badetitou/fluid-coding-site` repo; English product copy, real screenshots, no developer-docs
  identity.

## Works

- `packages/contracts`: zod contracts for graph, tags, change briefs, language providers, MCP tools,
  tasks, edits and agents/narrative; 40 tests pass. Three task read tools share the task schemas.
- `packages/contracts/src/tasks.ts`: Task, draft/patch, provider manifests, brief schemas and query
  helpers; fixture `fixtures/contracts/tasks.json`.
- `crates/fluid-core`: pure types + matrix/impact/tag logic with unit tests; `tasks/` adds the Task
  model/store, `board.py`-compatible Markdown parse/serialize and brief extraction.
- `crates/fluid-core/src/plugins`: typed plugin contracts and registry — `AgentPort`, `NarrativePort`,
  `LanguagePlugin`, patch/checkpoint types and pure hunk application.
- Edit slice: `/api/edits/propose`, list/get/apply plus `/api/checkpoints` and restore; workspace
  traversal is rejected, `propose` cannot apply, and every write checkpoints prior contents. zod
  contracts in `packages/contracts/src/edit.ts`.
- Agent/narrative plugins wired into the server: `fake`, `opencode`, `claude-code` behind `AgentPort`,
  plus `deterministic` and optional CLI LLM narrative behind `NarrativePort`. Routes are
  `/api/agents/*` and `/api/narrative/*`; zod contracts in `packages/contracts/src/agents.ts`.
- Language plugins wired into `fluid-core` and served through `/api/languages/plugins` and
  `/api/languages/query`: TypeScript, JavaScript, Java and Pharo Tonel; live Pharo remains a later
  adapter with the same trait.
- `crates/fluid-server`: axum app with health, matrix, impact, tags and `/api/tasks*` routes
  (list, create-local, get/patch, providers, brief, `local.md`).
- GitHub and GitLab OAuth device flows keep tokens server-side and load the active repository's open
  issues into the normalized task board when that provider is configured. The public OAuth client ids
  are bundled ([ADR-0019](./docs/decisions/ADR-0019-bundled-forge-client-ids.md)), so the sign-in
  buttons work without environment variables; `FLUID_*` variables remain optional overrides. Remote
  issues are read-only; GitHub pull requests are excluded.
- Forge secrets live under `~/.fluid-coding/forge` by default, outside every checkout
  ([ADR-0021](./docs/decisions/ADR-0021-forge-home-outside-workspace.md)).
- GitHub Cloud issue sync uses `https://api.github.com` verbatim; the Enterprise `/api/v3` suffix is
  only appended to an explicitly configured instance. `/api/tasks` loads `badetitou/Model` again.
- The macOS shell hands external `http:`, `https:` and `vscode:` links to the OS launcher, so
  verification URLs, task links and "Open in VS Code" work from the embedded WKWebView
  ([ADR-0020](./docs/decisions/ADR-0020-native-shell-external-links.md)).
- `crates/fluid-wasm`: facade over `fluid-core`.
- `crates/fluid-cli`: local executable with embedded web assets, loopback-only binding, port fallback
  and typed errors. On macOS it opens a native WKWebView window; `--no-open`/`--print-url` stay
  headless and non-macOS keeps the browser fallback. Closing the window shuts the server down.
  `scripts/build-app.sh` builds `dist/fluid-coding.app`; `scripts/install-local.sh` installs to
  `~/Applications` by default.
- **Real projects**: `crates/fluid-index` scans configured repos with the built-in language plugins,
  reads `.claude/issues/*.md`, `.fluid/tags/*.json` and `git status`, and `AppState` uses it instead of
  fixtures whenever a project is configured. `GET /api/health` exposes `dataSource` and indexer
  warnings; the status bar shows them. No project yet means demo mode.
- **First-run setup**: `/setup` guided form or chat, validated against shared zod/Rust contracts.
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
  right from General settings. General settings persist under the user's fluid home
  (`~/.fluid-coding/general-settings.json`), so saving works in the installed macOS app launched
  from Finder ([ADR-0022](./docs/decisions/ADR-0022-general-settings-home.md)).
- The project name in the top bar opens a scrollable switcher for configured projects, with a direct
  path to create another project through setup. A small GitHub/GitLab logo next to it opens the active
  repo on its platform, using the sanitized git `origin`.
- Opening the macOS app without an explicit workspace now shows a dedicated welcome window with
  recent local projects and a create-project action; `fluid .` still opens the requested checkout
  directly. The recent-project index lives at `~/.fluid-coding/projects.json` as designed.
- Full editing UI: persistent agent dock, patch review/apply, checkpoint restore, and a separate
  narrative panel. The Code page lazy-loads Monaco from the local package with bundled workers,
  static hover/go-to-definition, provider queries and a `vscode://file/...` escape hatch. Initial JS
  stays at 132.9 KiB gzip; Monaco is a non-initial chunk.
- The agent dock now behaves like an IDE chat: Ask/Edit/Review modes, repository context, issue and
  agent controls, prompt starters, conversation history, keyboard submit, and a dedicated Changes
  tab for patch review and reversible checkpoints.
- Chat history is durable per project in `.fluid-coding/sessions/`: successful runs append atomic
  JSON records, and the dock can list, reopen, rename, and delete conversations across restarts.
- Rust modules split to ≤300 lines for `tasks/` and `server/`; full Rust gate passes.
- Demo reels in `demo/` are built from real app screenshots by `scripts/make-demo-videos.sh`; task
  [local:1](./.claude/issues/1-demo-videos.md) is done.

## Next

1. Publish the Astro/MDX showcase site from `site/` to the public `badetitou/fluid-coding-site`
   Pages repo (the private repo's plan cannot host Pages), with docs, demo videos and a **Test me**
   button.
2. Verify the installed `.app` in server mode and harden the typed web client against Rust.
3. Persist local tasks to `.claude/issues/*.md`; POST/PATCH currently update the in-memory store only.
4. Add forge pagination/cache, GitLab token refresh, GitHub sub-issues/Projects and GitLab work
   items/boards/milestones. Open issue snapshots now work for both providers.
5. Add benchmark harness for matrix/impact; keep the bundle-size gate.
6. Start P0 in the fluid repo: publishable contracts package, then engine ports.

## Blockers

- P0 in `../fluid` requires a branch/PR; not started.
- SymbolLinker (Structure ids ↔ Model SCIP keys) still needs a real-repo spike.
- GitLab access-token refresh is not persisted; reconnection is needed after expiration.
- Live Pharo needs the PLexus/MCP adapter; the static Tonel provider is the POC fallback.

## Decisions

- [ADR-0012](./docs/decisions/ADR-0012-poc-scope.md): first POC includes editing, adapters,
  Monaco/LSP, more providers and optional LLM narrative.
- [ADR-0019](./docs/decisions/ADR-0019-bundled-forge-client-ids.md): bundled public OAuth client ids
  so forge sign-in needs no environment variable.
- [ADR-0020](./docs/decisions/ADR-0020-native-shell-external-links.md): the native shell hands
  external links to the OS launcher.
- [ADR-0021](./docs/decisions/ADR-0021-forge-home-outside-workspace.md): forge secrets live in the
  user's fluid home, not in the workspace.
- [ADR-0011](./docs/decisions/ADR-0011-task-tracking.md): normalized Task domain; local writes now,
  forge adapters later.
- [ADR-0010](./docs/decisions/ADR-0010-rust-core-wasm.md): Rust backend, WASM core, FAF budgets.
- [ADR-0007](./docs/decisions/ADR-0007-change-brief-trust.md): default trust mode is `propose`;
  `edit`/`auto` are explicit and always checkpoint.
- Structure workbench; map is home, Miller columns inspect.
- MCP tools first; opencode and Claude Code adapters are POC plugins behind one `AgentPort`.
- Tags and views are code in `.fluid/`.
- fluid-coding is a second shell on the extracted `@badetitou/fluid-*` platform.
