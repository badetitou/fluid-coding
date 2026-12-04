# Adding a plugin

fluid-coding is plugin-first. Every extension is a `PluginManifest` whose `kind` is one of six ports
([ADR-0064](./decisions/ADR-0064-kernel-ports.md)). Built-ins and installed plugins register through the
same call. Do not import a plugin implementation from a page or route; routes ask the registry.

Runtime tiers are in [ADR-0013](./decisions/ADR-0013-plugin-delivery-tiers.md); installing from a catalog
is in [ADR-0060](./decisions/ADR-0060-plugin-marketplace.md).

## 1. Choose the port and the runtime

| You want to... | Kind | Runtime |
| --- | --- | --- |
| add an agent (an ACP command) | `agent` | `process` |
| declare an MCP tool server to every run | `tools` | `process` |
| compute something over the Model and a change set | `analysis` | `process` (JSON-RPC stdio) or `wasm` |
| support another forge | `forge` | `process` (JSON-RPC stdio) |
| draw an analysis result in a review tab | `view` | `web` (a renderer bound to a result) |

`workspace` is native only. A built-in `agent` may also be `native` (the `fake` test double); nothing else
gets that exception. A manifest whose runtime the port does not accept is refused and reported by
`GET /api/plugins`.

## 2. Write the manifest

An installed plugin lives in `.fluid/plugins/<id>/plugin.json`:

```json
{
  "id": "acme-stats",
  "label": "ACME stats",
  "kind": "analysis",
  "runtime": "process",
  "version": "0.1.0",
  "contractVersion": 1,
  "capabilities": ["analysis:read"],
  "permissions": ["process:spawn"],
  "config": { "command": "./run.sh" }
}
```

Permissions are explicit: `workspace:read`, `workspace:write`, `tasks:read`, `network:out`,
`process:spawn`. `process:spawn` and `network:out` need the user's consent. Ids are unique across all ports.

## 3. Implement the contract

- **Agent**: `config.command` is an ACP command. The run adds the cwd, the model and the project's tool
  servers.
- **Tools**: `config` is `{ name?, command, args?, env?, enabledFor? }`, an MCP stdio server.
- **Analysis and Forge, process**: follow [contracts/process-plugins.md](./contracts/process-plugins.md).
  The reference plugins are `crates/fluid-server/fixtures/process/ref_analysis.py` and `ref_forge.py`.
- **Analysis, wasm**: follow [contracts/wasm-plugins.md](./contracts/wasm-plugins.md). The reference module
  is `fixtures/wasm/ref-analysis/`; rebuild it with `bash fixtures/wasm/build.sh`.
- **View**: `config` is `{ renderer?, binding? }`. A result that no built-in renderer draws is shown by
  `plugin-result` (metrics, table or tree, see process-plugins.md).

A plugin never receives a shell string, never writes data directly and never keeps a token: credentials
reach a Forge plugin in the params of one call.

## 4. Prove it

- a fixture showing the manifest and the expected output;
- a contract test against the zod and serde schema;
- a failure test: a malformed plugin is rejected or left unbound without taking down the host;
- a permission test for any requested side effect.

## 5. Install it

Publish a catalog entry (`id`, `version`, `description`, `source`, SHA-256 `checksum`) and list the
catalog in the project's `.fluid/plugins.json`. The Plugins page installs, enables and disables it; the
registry is rebuilt, and `GET /api/plugins` shows whether it is bound.

## Checklist

- [ ] The manifest is versioned and validated.
- [ ] The runtime is one the port accepts.
- [ ] The contract test and the drift fixture pass.
- [ ] No direct network, filesystem or write-store access from a `web` plugin.
- [ ] Docs, example and registration are in the same commit.
