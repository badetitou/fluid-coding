# Architecture

> Status: rewritten for the reset ([ADR-0063](./decisions/ADR-0063-reset-foundations.md),
> [ADR-0064](./decisions/ADR-0064-kernel-ports.md)), 2026-12-04. It describes what R1 to R4h built.

## 1. Shape

fluid-coding is a local-first workbench for coding with AI agents: tasks, per-task worktrees, agents over
ACP, review of what they changed, and session analysis. The browser is a view; the Rust server owns the
code Model, git, tasks, forge accounts, agent runs and plugins.

The product owns **no code graph**. One `model_core::Model` (`badetitou/model` 0.12) describes the project,
Structure (0.6) is a library that classifies it, and everything else is a plugin behind one of six kernel
ports.

```
┌──────────────────────────────────────────────────────────────┐
│ Browser (React 19, TypeScript): renders JSON, no domain logic │
│ Home · Board · Review (tabs = Views) · Plugins · Settings     │
└─────────────────────────────┬────────────────────────────────┘
                              │ HTTP + SSE
┌─────────────────────────────▼────────────────────────────────┐
│ fluid-server (axum): routes, stores, app state                │
│                                                               │
│  registry snapshot ── one manifest per plugin, one handle     │
│  ┌──────────┬──────────┬──────┬───────┬───────┬───────┐      │
│  │Workspace │ Analysis │ View │ Agent │ Forge │ Tools │      │
│  ├──────────┼──────────┼──────┼───────┼───────┼───────┤      │
│  │ native   │ native   │ web  │process│native │process│      │
│  │          │ process  │      │(ACP)  │process│ (MCP) │      │
│  │          │ wasm     │      │native │       │       │      │
│  └──────────┴──────────┴──────┴───────┴───────┴───────┘      │
│  process runtime: JSON-RPC over stdio · wasm: wasmtime        │
└───────────────┬──────────────────────────────┬───────────────┘
                │                              │
   ┌────────────▼─────────────┐   ┌────────────▼───────────────┐
   │ fluid-index (I/O)        │   │ fluid-core (pure, wasm32)  │
   │ git runner, Model build, │──►│ port traits, manifests,    │
   │ Structure, task files    │   │ registry, wire types, tasks│
   └──────────────────────────┘   └────────────────────────────┘
```

`fluid-core` never opens a file, runs a command, reads a clock or awaits a runtime. Time, paths, I/O and
processes are passed in by the layers above. `fluid-cli` embeds `apps/web/dist` in a loopback-only server
and opens a native macOS window (WKWebView).

## 2. Crates

| Crate | Role | Must not depend on |
| --- | --- | --- |
| `fluid-core` | Port traits, manifests, registry, wire types, task and session logic | tokio, axum, `std::fs`, `std::process`; its wire types carry no `model-*` or `structure-*` type |
| `fluid-index` | The only git runner (`git.rs`), `ModelIndex`, Structure analysis, task files, worktrees | axum |
| `fluid-server` | Routes, app state, registry build, ACP runs, forge, marketplace, process and wasm runtimes | — |
| `fluid-cli` | Native shell: embedded web assets, loopback binding, WKWebView | `0.0.0.0` binds |

Direction is one-way: `cli → server → index → core`. A feature that would put I/O in `core` becomes a port
and an adapter.

## 3. The kernel

Six ports. Each port is a trait or a data shape in `fluid-core/src/plugins`; each implementation is a
plugin with a `PluginManifest` whose `kind` is its port.

| Port | Core contract | Runtimes accepted | Built-in plugins |
| --- | --- | --- | --- |
| Workspace | `WorkspacePort` (blocking: diffs, worktrees, branches, merge, push) | native | `workspace:git` |
| Analysis | `AnalysisPort` (`results()`, `run(result, base)`) | native, process, wasm | `model`, `structure` |
| View | manifest only: `{ renderer?, binding? }` | web | `changes`, `analysis`, `structure-matrix`, `structure-graph`, `architectural-map` |
| Agent | `AgentPort` | process (ACP command); native for the `fake` double | `opencode`, `claude-code`, `codex`, `fake` |
| Forge | `ForgePort` (reviews, issues, device sign-in, checks) | native, process | `forge:github`, `forge:gitlab` |
| Tools | `ToolsPort` (`declare(project)`, an MCP stdio server) | process | `pharo` (PLexus) |

Rules that hold across ports:

- **One registry.** `PluginRegistry` holds, per port, the manifests and the bound `PortHandle` (an enum with
  one variant per port, read through typed accessors). Routes look plugins up there and nowhere else. Ids
  are unique across ports. A manifest the registry refuses (invalid, duplicate, runtime not accepted) is
  reported by `GET /api/plugins` and logged; the others still load.
- **Built-ins are plugins.** They register through the same call as installed plugins. A plugin the port
  cannot run yet stays listed with `bound: false` and an `unboundReason`.
- **One selection place per port.** Provider choice (`ForgeKind` to plugin) lives in `forge/select.rs`;
  agent choice in `agents/resolve.rs`. No route matches on a provider or a kind.
- **Secrets stay in the kernel.** Forge accounts and tokens live in `ForgeService`; a plugin receives
  credentials for one call and keeps nothing.
- **Plugins are sandboxed by contract.** Process plugins are stateless and killed after each call; WASM
  modules have no file, clock or network access.

### Registry snapshot

The registry is built once at startup from the built-ins and `.fluid/plugins/<id>/plugin.json`, then kept in
app state. It is rebuilt as a whole when the active project changes or a marketplace plugin is installed,
enabled or disabled. A manifest edited by hand shows up at the next rebuild or restart, not on the next
request. Rebuilds keep the Model and Structure caches because the services are shared with app state. At
build time the registry asks each installed process or wasm Analysis plugin for its result names, in
parallel, each under the smaller of its own `timeoutMs` and 5 s.

### Installing a plugin

An agent, a review tool, a forge provider or an MCP tool server is a plain-file catalog entry
([ADR-0060](./decisions/ADR-0060-plugin-marketplace.md)): the project's `.fluid/plugins.json` names the
catalog; the server installs a manifest into `.fluid/plugins/<id>/` after the checksum and id/version checks,
then the registry binds it. `process:spawn` and `network:out` need user consent
([ADR-0013](./decisions/ADR-0013-plugin-delivery-tiers.md)). The authoring guide is
[plugin-authoring.md](./plugin-authoring.md).

### Process and WASM runtimes

- **Process** ([contracts/process-plugins.md](./contracts/process-plugins.md)): JSON-RPC 2.0 over
  newline-delimited stdio. A plugin is stateless: one process per call, `initialize` handshake first, then
  `analysis/results`, `analysis/run` or one `forge/<operation>` per `ForgePort` method. Timeout, stdout cap,
  process group killed on every outcome, typed `ProcessError` codes, the account token redacted from every
  log and error.
- **WASM** ([contracts/wasm-plugins.md](./contracts/wasm-plugins.md)): an Analysis plugin as a core module
  run in-process by wasmtime, speaking the same messages. Four exports, one import (`fluid.log`), fuel,
  memory, deadline and size limits, typed `wasm_*` errors. The Model snapshot is passed inline.
- **Model snapshot**: an Analysis plugin reads the Model through `model-core`'s own serialization, written
  atomically to `.fluid-coding/cache/model/` once per Model revision.

## 4. Model and Structure

```
checkout ──► model-factory (detect, tree-sitter, model-lang-*, optional SCIP) ──► model_core::Model
                                  │
                  fluid-index::ModelIndex (build, update, analyze, snapshot)
                                  │
              ┌───────────────────┴──────────────────┐
     model plugin (status, analysis)      structure plugin (matrix, graph, impact)
```

`ModelIndex` is the one adapter around `model-factory`. Model detects the languages (Rust, TypeScript, Java,
Python, Pharo) and builds the `Model`; fluid-coding adds no language knowledge and no graph algorithm.
`refresh` updates from the paths git reports dirty now or at the previous update; a moved `HEAD` or a root
outside git falls back to a full update. `model-analysis` provides cycles, self loops, degrees and unused
entities. The server builds the Model on the blocking pool when a project is activated or a review worktree
is selected, so `/api/health` never waits. Each rebuild bumps the model generation and each analysis is
computed once per generation. The per-file fragment cache is `.fluid-coding/cache/model/`.

Structure (`structure-model`, pinned by git tag) runs in-process on the same `Model`: no second build, no
subprocess. It reads `.structure/rules.toml` or else `builtin_rules_for(Model)`, then computes the
classification, the matrix and the view graph once per generation. Impact turns `git diff <base>` into the
Model entities holding changed lines and calls `structure_model::impact` (callers, three hops). Matrix cells
and graph nodes carry Model entity keys. `fluid-core::structure_view` is a thin camelCase mirror of what the
UI reads; `fluid-index/structure_wire.rs` is the only place that maps Structure's own types. Every answer
carries a typed `state`: `indexing`, `ready`, `unsupported` or `failed`. See
[contracts/structure.md](./contracts/structure.md).

## 5. Wire contracts

Rust is the source of truth.

1. Wire structs live in `fluid-core` with `serde(rename_all = "camelCase")`, except where a contract
   deliberately uses `snake_case` (trust modes, task status query values).
2. TypeScript types are generated with ts-rs where the contract is in `fluid-core`
   (`pnpm contracts:gen`, [ADR-0034](./decisions/ADR-0034-generated-contracts.md)); CI rejects drift. Other
   contracts are hand-written zod schemas in `packages/contracts`. Shared fixtures in
   `fixtures/contracts/` are tested from both sides.
3. zod validates untrusted boundaries: agent output, server JSON, URL state, plugin manifests and plugin
   results.
4. A contract change updates the Rust struct, `packages/contracts`, the fixture and both sides' tests.
5. No `any` in TypeScript; no panics in request paths in Rust.

## 6. Request path

- No handler calls git or the filesystem on every request; Model and Structure answers are cached by
  generation. Mutations bump the generation.
- Every response is typed, size-bounded and trace-instrumented. Errors map to typed codes.
- `/api/health` is cheap and never waits for the index.
- The local API refuses foreign `Host` and `Origin` headers
  ([ADR-0030](./decisions/ADR-0030-local-api-origin-policy.md)).
- Routes that use a plugin resolve it from the registry snapshot: `/api/structure/*`, `/api/model/*`,
  `/api/analysis/{id}/{result}`, `/api/forge`, `/api/agents/*`, `/api/plugins`, `/api/review/tabs`.

## 7. Agents and sessions

An agent is an ACP command in a manifest ([ADR-0054](./decisions/ADR-0054-agents-through-acp.md)). A run
resolves its agent through the registry and adds what only the run knows: the command saved in General
settings, the chat's model, the cwd (the project or a task worktree), the tool servers of the enabled Tools
plugins and the telemetry key. They are declared in ACP `session/new`
([ADR-0057](./decisions/ADR-0057-project-mcp-servers-in-session-new.md)). General settings store a default
agent id; a run with no usable default is refused with a typed error before a task start creates its
worktree.

Session analysis reads loopback OTLP spans ([ADR-0027](./decisions/ADR-0027-genai-trace-model.md)),
normalized into `.fluid-coding/traces/`, or the chat transcript when no span matches. Rust builds the graph
and its layout; React Flow only renders it ([ADR-0028](./decisions/ADR-0028-session-analysis-rendering.md)).

## 8. Storage

```
.claude/issues/NNNN-slug.md        # canonical local tasks
.fluid/plugins.json                # catalog, switches and per-plugin options for this project
.fluid/plugins/<id>/plugin.json    # installed plugins
.structure/rules.toml              # Structure's cell rules; absent: built-in rules
.fluid-coding/project.json         # project and member repositories
.fluid-coding/cache/model/         # gitignored: fragment cache and Model snapshots
.fluid-coding/sessions/            # gitignored: chat history
.fluid-coding/traces/              # gitignored: OTLP spans
.fluid-coding/worktrees/           # gitignored: one worktree per started task
~/.fluid-coding/                   # user home: forge secrets, general settings, projects.json
```

A project is a local, multi-repo workspace ([ADR-0014](./decisions/ADR-0014-projects-and-multi-repo-workspaces.md)).
The server activates one at a time; `~/.fluid-coding/projects.json` lets the shell switch.

## 9. Web shell

- React 19 and Vite, no antd; shadcn/ui (Radix + Tailwind) on the theme tokens, no hardcoded colors in components (ADR-0082).
- Route-level code splitting; initial JS budget 220 KB gzip ([ADR-0082](./decisions/ADR-0082-shadcn-tailwind-ui.md)).
- The review bar renders `GET /api/review/tabs` as given. A View is bound to an analysis result and drawn by
  one of six renderers: `changes`, `session-analysis`, `structure-matrix`, `structure-graph`,
  `architectural-map` (the `tags.map` answer, ADR-0081) and `plugin-result` (metrics, table or tree for any
  plugin result).
- Lists over 100 rows are virtualized; the matrix and graph draw only what is in view.
- State: the URL for selection, a small store for server cache. No graph semantics in the client.
- The agent dock is persistent across routes; its width is a browser-local preference.
