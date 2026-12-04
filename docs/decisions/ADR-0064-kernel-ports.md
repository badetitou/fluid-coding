# ADR-0064 — Kernel ports: six ports, one manifest, one registry

- Status: proposed
- Date: 2026-12-03
- Deciders: Benoit
- Builds on: ADR-0063 (reset foundations). Keeps the delivery tiers of ADR-0013 and the MCP tool
  declaration of ADR-0057. Supersedes the plugin kinds of ADR-0008.

## Context

`PluginKind` has six values (agent, language, narrative, editor, forge, analysis) that do not match what the
product does. `PluginRegistry` stores id strings per kind although its doc says trait objects. Built-in
manifests are gathered by hand in `fluid-server/src/setup/mod.rs`; manifests installed from the marketplace
(`.fluid/plugins/<id>/plugin.json`) only reach the review-tab catalog. Routes look plugins up in three
different places, and `ForgePort` has no caller.

## Decision

1. **Six ports**: Workspace, Analysis, View, Agent, Forge, Tools (MCP tool servers, declared to every agent
   session, ADR-0057). `PluginKind` is exactly these six. Language, Narrative and Editor are removed.
2. **One manifest, one registry.** Every plugin, built-in or installed, is a `PluginManifest` whose `kind` is its
   port. The registry holds, per port, the manifests and the bound implementation for each id. It is the only
   place routes look plugins up. Built-ins register through the same call as installed plugins. Ids are unique
   across all ports.
3. **Runtimes** (ADR-0013 kept): `native` (Rust built-in), `process` (external executable), `wasm` (sandboxed
   module), `web` (UI renderer). The table applies to installed plugins:

   | Port | Accepted runtimes |
   | --- | --- |
   | Agent | process (ACP command) |
   | Tools | process (MCP stdio server) |
   | View | web (a renderer bound to an analysis id) |
   | Analysis | native, process (JSON-RPC over stdio, R4g), wasm (wasmtime, same messages, R4h) |
   | Forge | native, process (JSON-RPC over stdio, R4g) |
   | Workspace | native |

   **Built-in exception**: a built-in Agent may also be `native`, for in-process test doubles (`fake`). No other
   port and no installed plugin gets it. Acceptance is source-aware (`accepts_from(runtime, source)`).
   A marketplace plugin may bring data-only manifests, process plugins and wasm plugins; `process:spawn` and
   `network:out` need user consent (ADR-0013).
4. **Typed handles.** The implementation bound to a plugin is a `PortHandle`, an enum with one variant per
   port (`Agent`, `Analysis`, `Forge`, `Tools`, `Workspace` hold a trait object; `View` holds resolved data),
   read through typed accessors (`agent(id)`, `forge(id)`, `analysis(id)`, `workspace()`, ...). `bind`
   refuses a handle whose port differs from the manifest's kind (`HandleMismatch`). No type erasure. Every
   port has a variant since R4f. A plugin the port cannot execute (an installed `process` or `wasm`
   Analysis, a command-less Agent) is listed with `bound: false`.
5. **Refusals are typed**: invalid manifest, duplicate id, runtime not accepted by the port, unknown plugin,
   handle mismatch. An installed manifest that is refused is reported (`GET /api/plugins`, `refused`) and
   logged; the others still load. An installed manifest whose port cannot execute it yet is listed with
   `bound: false`.
6. **Fluid Agent is removed**: settings pick a default Agent plugin; opencode, Claude Code and Codex become
   built-in ACP agent manifests; `fake` stays the test double.
7. **The Pharo live plugin is removed**; languages come from Model only.

## Migration

Each step is its own PR.

- R4a: registry, six kinds, `GET /api/plugins`, `pharo-live` removed (this ADR).
- R4b: Agent port (ACP manifests, delete `fluid.rs`, default agent setting, marketplace agent install).
- R4c: Tools port.
- R4d: Forge port (routes use the trait; GitHub and GitLab as two built-ins).
- R4e: Analysis and View (Analysis trait over Model and change set; Structure and model-analysis built-ins;
  review tabs become View plugins bound by analysis id, no hard-coded renderer map).
- R4f: Workspace port (one git runner replacing the private `git()` helpers in `fluid-index`).
- R4g: process runtime contract for Analysis and Forge.
- R4h: wasm runtime for Analysis (wasmtime, the R4g messages; see "WASM runtime (R4h)").

## Agent port (R4b)

An agent is an ACP command in a manifest, not code. opencode, Claude Code and Codex are built-in `process`
manifests (`config.provider`, `config.command`); an installed `process` agent carries its command in
`config.command` (else `entry`) and is bound to the same `ConfiguredAgent` adapter. `fake` stays the native
double. A run resolves its agent through `PortRegistry::agent(id)` and adds what only the run knows: the
command saved in General settings (it overrides the manifest's), the chat's model, the cwd, the project's
tool servers and the telemetry key. The registry holds the manifest, never the run context. General settings
store `defaultAgent` (an agent id) in place of `selected`; a stored provider id migrates to its built-in agent,
and a provider without one (Copilot, DeepSeek Harness) reads as no default. A run that names no agent uses the
default; an unset, unregistered or unbound default is a typed refusal (`noDefaultAgent`,
`unknownDefaultAgent`, `unboundDefaultAgent`), checked before a task start creates its worktree.

## Tools port (R4c)

A tool server is an MCP stdio command in a manifest, not code. `PortHandle::Tools` holds a `ToolsPort`
(`declare(project)` returns the server a run declares, or none when the plugin is not enabled there). A
`process` manifest whose `config` is `{ name?, command, args?, env?, enabledFor? }` is bound to
`ConfiguredTools`; `command` is one program (relative to the plugin directory when it has a `/`), and
`enabledFor` lists project kinds (absent: every project). One without a `command` stays listed, unbound, with
`unboundReason` in `GET /api/plugins`; a non-`process` Tools manifest is refused by the registry like any
runtime the port does not accept. PLexus is the built-in `pharo` manifest, enabled for pharo-kind projects, and
takes its command from `pharoConfig.command`. `agents/tool_servers.rs` no longer looks at the project kind: every
run (task start, chat, `/api/agents/{id}/run`) declares the servers of the bound plugins that are enabled for
the active project, resolved on PATH. An empty command or a program missing at run time refuses the run with a
typed message; there is no run without the declared tools. `GET /api/tool-servers` and the Project settings
tab show what the next run declares. An installed agent or tool command that is a relative path with a `..`
component, and a tool `env` with an empty or `=`-containing key, leave the plugin listed unbound with a reason.
Two enabled servers with the same name refuse the run (`DuplicateName`, naming both plugins). Still out: a fluid MCP server over Model and analysis (needs R4e),
per-agent tool filtering.

## Forge port (R4d)

`ForgePort` (in `fluid-core`, still pure and wasm32-clean) is widened from `fetch(ForgeRequest)` into the typed
operations the kept workflow needs: reviews (list, get, open, create, merge), linked requests and their CI
checks, issues (list, create, close, native sub-issue link), the device sign-in (start, poll), and two pure
reads: `repository_slug(remote)` and `issue_task(slug, issue)`. Every async operation returns a boxed future
(`ForgeFuture`) of `Result<_, ForgeError>`. An operation a plugin does not offer keeps its default body and
answers `ForgeError::Unsupported { plugin, operation }`; `supports(operation)` lets a caller refuse before any
work (a sub-issue parent on GitLab), and a route turns it into a 422. `fetch` and `ForgeRequest` stay as the
wire shape of `POST /api/forge`, which the kernel answers.

Accounts and tokens stay in the kernel (`ForgeService`): the account store, the pending device sign-ins and
the stored token. A plugin receives `ForgeCredentials` (account id, kind, base URL, token; `Debug` hides the
token) for one call and keeps nothing; a finished device sign-in returns a `DeviceIdentity` that the kernel
stores. `forge:github` and `forge:gitlab` are two built-in plugins (`GitHubForge`, `GitLabForge`), each
implementing the whole trait over the shared HTTP helpers (`http.rs`); GitLab does not offer linked requests or
native sub-issues. Provider choice is in one module, `forge/select.rs`: kind to plugin id, plugin from the
registry snapshot (`bind`), and a remote matched by asking each plugin in board order (`resolve_remote`).
Routes call `forge::bind(state, kind)` and the `BoundForge` it returns; none matches a `ForgeKind`
(`git grep 'ForgeKind::' crates/fluid-server/src/routes` is empty). The device routes take the provider as a
path segment (`/api/forge/{provider}/device`), so web paths are unchanged. A test registers a fake Forge
plugin and drives `/api/forge` through it. Process Forge plugins and their wire protocol came in R4g.

## Analysis and View ports (R4e)

`AnalysisPort` (in `fluid-core`, pure, wasm32-clean, no `model-*` or `structure-model` dependency of its own)
names the results a plugin offers (`results()`: `structure.matrix`, `structure.graph`, `structure.impact`,
`model.status`, `model.analysis`) and answers one with `run(AnalysisRequest { result, base })`, a boxed future
like `ForgeFuture`. The answer is an `AnalysisOutput`: an untagged enum over the existing wire types
(`StructureMatrixResponse`, `ModelStatus`, ...), so a route serializes it with no conversion and the wire
contracts of `/api/structure/*` and `/api/model/*` do not change. `output.state()` maps every variant to the one
set of states (`indexing`, `ready`, `unsupported`, `failed`): an indexing, unsupported or failed Model is a
result, not an error. `AnalysisError` is for a refused question (unknown result, not ready, Model failed,
analysis stopped); the server maps it to 404, 409, 503 and 500 with the same codes as before. `refresh()` has a
default body that answers `Unsupported`; only `model` overrides it (`POST /api/model/refresh`). The Model, its
cache and the I/O stay in `fluid-server` (`ModelService`, `StructureService`); `ModelPlugin` and
`StructurePlugin` (`analysis_plugins.rs`) implement the port over them and share those services with app state,
so a registry rebuild keeps the caches. `PortHandle::Analysis` holds the trait object; routes call
`analysis_plugins::answer(state, id, request)`, which resolves `registry.analysis(id)` (an unbound id is a typed
503 `analysis_unbound`). A test registers a fake Structure plugin and drives `/api/structure/matrix` through it.
An installed Analysis plugin with runtime `wasm` is bound by the R4h runtime when its module loads and answers its handshake; `process` binds in R4g.

A View is a `web` manifest and carries no code. Its `config` is `{ renderer?, binding? }`: `binding` is
`{ analysis, result }` (the result `<analysis>.<result>`) or `{ source: diff | sessions }` for the two kernel
sources; `renderer` is one of the four kinds the web ships (`changes`, `session-analysis`, `structure-matrix`,
`structure-graph`). A renderer alone reads its default binding; a binding alone picks the renderer that draws it;
both must agree. `PluginRegistry::bind_views()` resolves each View against the registry after the analyses are
bound and binds it (`PortHandle::View(ResolvedView)`, data, not a trait object), or leaves it listed with
`unboundReason`: analysis not registered, registered but not bound, result not offered, no renderer draws it,
renderer and binding disagree, invalid config. The review-tab catalog is gone: `GET /api/review/tabs` is
`registry.review_tabs()`, the View plugins of slot `review.tab` in registration order (built-ins, then installed),
each with `bound`, `renderer`, `binding` and `unboundReason`, plus the refused manifests as `errors`. The built-in
tabs are View manifests `changes`, `analysis`, `structure-matrix` and `structure-graph` (the ids of Views and
Analyses share one namespace, so the matrix tab no longer takes the id `structure`; `/review/structure` and
`/review/graph` become `/review/structure-matrix` and `/review/structure-graph`, and `/review/analysis` is
unchanged). Manifests written in the older review-tab shape (`kind: session-analysis`) still load, as Views with
that renderer and its default binding. The review bar in the web renders the catalog as given: an unbound View is
dimmed, with its reason on hover and on its page. Because the registry is a snapshot, a hand-edited View manifest
shows up at the next rebuild (install, enable, disable, project switch) or restart, not on the next request.
Still out (as of R4e; the process and WASM Analysis runtimes landed in R4g and R4h): third-party renderer code,
MCP exposure of analysis results.

A fifth renderer, `plugin-result` (R4i), draws the `{ state, data }` of a plugin Analysis. It has no default
binding, so a View that names it must also name a `{ analysis, result }`; a binding alone picks it when no typed
renderer reads that result. `ReviewTabKind::draws(binding)` is the rule: a typed renderer draws its one result,
`plugin-result` draws any analysis result that is not one of the five built-in typed names (`model.status`,
`model.analysis`, `structure.matrix`, `structure.graph`, `structure.impact`) and never a kernel source. A
built-in result with no renderer (`model.status`) therefore stays unbound with "no renderer draws it", and a
result the analysis does not offer stays unbound with "offers no result". The kernel still does not read `data`;
the optional `metrics` and `table` display shapes live in `docs/contracts/process-plugins.md` and are read by the
web renderer alone, with a bounded JSON tree for everything else. The kind needs the capability `analysis:read`.

## Workspace port (R4f)

`WorkspacePort` (in `fluid-core`, pure, wasm32-clean: types and a trait, no `std::process`) is the only way the
kernel touches a repository. Its operations are blocking (git is a child process), so the server calls them on
the blocking pool as it did before; there is no boxed future. They are the ones the kept workflow uses:
`changed_files` and `diffs` (a change set against a base), `current_branch`, `origin_url`, worktrees
(`list_worktrees`, `existing_task_worktree`, `start_task_worktree`, `review_worktree`), branches
(`list_local_branches`, `start_branch`, `preview_branch_delete`, `delete_branch`), `merge_branch`, `push_branch`,
`pull_request_base`, and the two facts the Model and Structure impact read: `checkout_state(root)` (`HEAD` and
dirty paths) and `diff_patch(root, base, context)`. Each operation keeps its own typed error
(`BranchStartError`, `WorktreeStartError`, `MergeError`, `PushError`, ...), moved to `fluid-core` with the
types; the variants a route matches on are unchanged, and the git-backed ones wrap a `GitError`
(`Spawn`, `Failed { stderr, stdout, code }`, `NotUtf8`) whose display is git's own stderr, so the message the
user reads is what it was. Two variants are new where a string stood in for a cause: `NotAWorktree` and
`BranchKept`.

`fluid-index/src/git.rs` is the one runner: an argv with no shell (`git -C <dir> args...`), optional env, a
`tracing` span per call, and helpers for text, lossy text (diff content), lines, one line, and "did it exit
zero". It is the only `Command::new("git")` outside tests (`git grep -n 'Command::new("git")' -- crates ':!*test*'`);
the ten private `git()` / `git_line()` / `git_run()` / `git_output()` helpers are gone, and so is the one in
`routes/review.rs`. `workspace:git` (`GitWorkspace`) is the built-in `native` plugin implementing the trait
over the existing modules, bound as `PortHandle::Workspace`; `registry.workspace()` returns the first bound
Workspace plugin, and routes reach it through `AppState::repository()` (a typed 503 `workspace_unbound` when
none is bound). `ModelIndex` takes the Workspace plugin it reads git through, so the Model's incremental
update and Structure's impact use the same port. Routes, wire contracts and behaviour are unchanged; the
registry listing now shows `workspace:git` as bound. A test registers a fake Workspace plugin in a directory
that is not a repository and drives `/api/changes`, `/api/worktrees` and `/api/repo` through it. Still out:
non-git and remote workspaces, project registry storage.

## Process runtime (R4g)

An installed `process` Analysis or Forge plugin speaks one documented contract, JSON-RPC 2.0 over stdio
(`docs/contracts/process-plugins.md`, fixture `fixtures/contracts/process-plugin.json`), and needs no
per-plugin code. `fluid-server/src/process_plugin/` holds one client (`client.rs`) and two adapters over
it: `ProcessAnalysis` implements `AnalysisPort`, `ProcessForge` implements `ForgePort`; the registry binds
every installed manifest whose `config` carries a runnable command (the Tools rules: one program, relative
paths contained in the plugin directory, `env` keys checked) and leaves the others listed unbound with the
reason. `fluid-core` stays pure: it gains only `PluginResult { state, data }`, the `AnalysisOutput::Plugin`
variant and `Deserialize` on `AnalysisState`; the process, the I/O and the snapshot are in `fluid-server` and
`fluid-index`.

A plugin is **stateless**: a process per call, started from `config.command` with the plugin directory as cwd.
The kernel sends `initialize` first and checks the answer (`protocolVersion`, `id`, `kind`); only then does it
send the call, so credentials never reach a process that is not the plugin the manifest names. A call has a
timeout, a cap on stdout, stderr drained to `tracing` (truncated), and ends by killing the process group, on
every outcome and when the future is dropped. Failures are typed (`ProcessError`: spawn, handshake, timeout,
output too large, protocol, crashed, rpc, bad result, io), each with a stable code. Analysis results are
`{ state, data }` with the four existing states, served at `GET /api/analysis/{id}/{result}`. Forge has one
`forge/<operation>` method per `ForgePort` operation over the `fluid-core` types; `supports()` reads the
manifest's `forge/<operation>` capabilities, and "method not found" reads as `Unsupported`. The account's
token is in the params only and redacted, raw and JSON-escaped, from stderr, error messages and malformed
lines before they reach a log or an error body; tests assert it is absent from argv, env, logs and errors.

An Analysis plugin reads the Model through a **snapshot**: `ModelIndex::ensure_snapshot` writes the Model with
`model-core`'s own serialization to `.fluid-coding/cache/model/snapshot-<run>-r<revision>.json`, atomically
(temp file, rename), once per Model revision and reused by every call on it. The revision is a process-unique
counter read under the index lock; the newest 2 files of the run are kept for calls still reading the previous
one, and files of earlier runs go once older than 60 s. The process runs without the server's environment
(an allowlist plus the manifest's `env`), at most 8 run at once (`process_busy` otherwise), a symlink out of
the plugin directory is refused, and on non-unix only the direct child is killed. A checkout whose git status
cannot be read fails the call instead of sending an empty change set. The call also carries the root, the review base and the change set (`changedPaths`). The registry asks a new plugin for
its result names (`analysis/results`) once, when it builds, in parallel on their own threads and each under
at most 5 s; a plugin that does not answer stays unbound with the reason. Open points: a View bound to a process result is listed in the review bar but unbound ("no
renderer draws it"), as the web ships renderers for its four kinds only; `repository_slug` is matched on
`config.host`, `issue_task` is not offered (so a process Forge shows no cards on the board). Choosing the Forge
of an account came after R4g: see "Forge plugin per provider".

## WASM runtime (R4h)

An installed Analysis plugin with `"runtime": "wasm"` is a core WASM module run in-process by **wasmtime**
(`docs/contracts/wasm-plugins.md`, reference module `fixtures/wasm/ref-analysis/`). It speaks the R4g messages
(`initialize`, `analysis/results`, `analysis/run`), so an author writes the same handlers for a process or a
module. The shared layer is `process_plugin/message.rs` (requests, handshake check, response decoding,
`analysis/results` and `analysis/run` parsing); the stdio client and the WASM host both call it, and the WASM
errors reuse `ProcessError` for message faults. `fluid-server/src/wasm_plugin/` holds the runtime
(`spec`, `module`, `call`, `analysis`, `error`); `fluid-core` is untouched and still compiles to wasm32 with no
wasmtime in its tree. wasmtime is pinned (`=51.0.0`, `default-features = false`: `runtime`, `cranelift`, `std`;
no WASI, no component model, no async) in the workspace and used by `fluid-server` only.

The ABI is four exports (`memory`, `fluid_alloc`, `fluid_free`, `fluid_call`) and at most one import, `fluid.log`;
any other import (every WASI function included) keeps the plugin listed unbound with the import named. A module
has no file, clock or network access, so `analysis/run` carries the Model snapshot **inline**: the kernel reads
the file R4g already writes (once per Model revision) and copies it, as is, into `params.modelSnapshot`.
The module is compiled once per registry build, with its handshake and `analysis/results` asked in parallel
under the 5 s discovery deadline (a handshake then holds for the life of the module, which cannot change, so a
call is one message, not two). Every call is a fresh `Store` and instance on the blocking pool, under fuel
(instructions), a memory cap (`StoreLimits`), an epoch deadline (wall clock, 10 ms ticks from one shared
thread), and input and output caps; 8 calls run at once. Each exceed is typed (`wasm_fuel`, `wasm_memory`,
`wasm_timeout`, `wasm_output`, `wasm_input`, `wasm_trap`, `wasm_abi`, `wasm_busy`) and reaches the route as a 500
with that code; nothing a module does can stop the server.

Cost, measured on the release `fluid-server` binary (macOS arm64, thin LTO, stripped): 19.3 MB before, 25.2 MB
after (+5.9 MB, +31%); a cold release build of `fluid-server` went from 1 min 48 s to 1 min 59 s wall clock
(312 s to 469 s of CPU). Cranelift
is most of that cost, and it is kept for speed: the instruction budget bounds a module's work, not how fast
the engine runs it. This supersedes the `wasm` tier of
ADR-0013 ("worker or server", "validated JSON") for Analysis: the host is the server, the data is the R4g
messages. Out: WASM on other ports (Forge, View, Tools), WASI, the component model, a plugin SDK crate; the web
host for `wasm` stays undefined.

## Forge plugin per provider

An installed process Forge declares the provider it serves in `config.provider`, among the providers fluid
knows; `ForgeKind` stays closed (`github`, `gitlab`). General settings gain `forgePlugins`, a map from provider
slug to the plugin id chosen for it; an unset provider uses the built-in `forge:<slug>`, which is never
stored. `forge/select.rs` stays the one place a plugin is picked: `plugin_id(kind, chosen)` reads the
setting, and `bind`, `fetch` and `resolve_remote` all go through the same `pick`. A chosen plugin that is
missing, unbound or declares another provider is a typed `ForgeError` and an `error` log, never a silent
fallback to the built-in; the board's remote resolution returns it too, so the board shows the error instead
of empty cards. Saving is checked against the registry: a plugin that is not bound or does not serve the
provider, or an unknown provider, is a 400 with code `invalid_forge_plugin` and nothing is written. The
settings view lists, per provider, the bound Forge plugins that serve it (built-in first), the effective
`selected` id and an `error` when it cannot serve; the web shows the picker only when more than one plugin
serves a provider, or when the saved choice is broken so it can be undone. Accounts and tokens are unchanged:
the kernel store keeps them and lends one account's credentials to the chosen plugin for one call. A test
selects the scripted `ref_forge.py` for `github` and asserts the board refresh and `listReviews` reach it and
the token only arrives in the params. A process Forge still offers no `issue_task`, so the board lists no
cards from it; mapping an issue to a task for a plugin stays open.

## Consequences

- One listing answers "what is installed and what can run": `GET /api/plugins`.
- Installed manifests written in the older review-tab shape (`kind: changes`, ...) load as `view` plugins on the
  `web` runtime, with that renderer and its default binding (R4e keeps them readable).
- The registry is built once at startup from the built-ins and the project's `.fluid/plugins/`, and kept in
  app state. It is rebuilt as a whole when the active project changes or a marketplace plugin is installed,
  enabled or disabled; a manifest edited by hand is picked up at the next of those events or restart.
- Built-in agents are bound as default-configured instances (R4b, below).
- `model` and `structure` are bound Analysis plugins (R4e); the review tabs are bound View plugins.
- `workspace:git` is the bound Workspace plugin (R4f); every port now has a typed handle.
