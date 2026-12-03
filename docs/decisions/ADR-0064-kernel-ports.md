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
   | Analysis | native, process (JSON-RPC over stdio, contract to define), wasm (contract to define) |
   | Forge | native, process |
   | Workspace | native |

   **Built-in exception**: a built-in Agent may also be `native`, for in-process test doubles (`fake`). No other
   port and no installed plugin gets it. Acceptance is source-aware (`accepts_from(runtime, source)`).
   A marketplace plugin may bring data-only manifests, process plugins and wasm plugins; `process:spawn` and
   `network:out` need user consent (ADR-0013).
4. **Typed handles.** The implementation bound to a plugin is a `PortHandle`, an enum with one variant per
   port trait (`Agent(Arc<dyn AgentPort>)`, `Forge(Arc<dyn ForgePort>)`), read through typed accessors
   (`agent(id)`, `forge(id)`). `bind` refuses a handle whose port differs from the manifest's kind
   (`HandleMismatch`). No type erasure. A port without a trait yet (Analysis, View, Tools, Workspace) has no
   variant; each later slice adds one. Their plugins are listed with `bound: false`.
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
- R4h: wasm runtime for Analysis.

## Consequences

- One listing answers "what is installed and what can run": `GET /api/plugins`.
- Installed manifests written in the older review-tab shape (`kind: changes`, ...) load as `view` plugins on the
  `web` runtime until R4e replaces that shape.
- The registry is rebuilt per request from the built-ins and the project's `.fluid/plugins/`; caching
  waits until bound handles carry state (R4b).
- Built-in agents are bound as default-configured instances; runs still build their adapter per request until
  R4b.
- Structure is listed unbound until the Analysis trait exists.
