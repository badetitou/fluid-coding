# AGENTS.md — rules for humans and AIs

Read [STATUS.md](./STATUS.md) first, then this file. The design is in
[docs/architecture.md](./docs/architecture.md). Decisions that change a boundary become ADRs in
`docs/decisions/` (the list in force is `docs/decisions/README.md`).

## Non-negotiables

1. **Rust-first backend, FAF.** The server, the Model, git, analyses and plugin hosting live in Rust.
   TypeScript renders and calls the API. Do not move domain logic into React to ship faster.
2. **No code graph of our own.** The project's code facts come from one `badetitou/model` `Model`;
   Structure classifies it as a library. Do not add a language provider, a graph, a classifier or a
   graph algorithm to this repository.
3. **Every integration goes through a port.** Workspace, Analysis, View, Agent, Forge and Tools
   (ADR-0064). A new capability is a manifest, an implementation and a test; it never adds a special case
   in a route or a component.
4. **One selection place per port.** No `match` on a provider or a kind outside it (`forge/select.rs`,
   `agents/resolve.rs`). Routes call the registry; they never name a plugin.
5. **One pure core.** `fluid-core` has no I/O, no async runtime, no filesystem, no process, no network,
   and compiles to native and `wasm32`. I/O belongs in `fluid-index` or `fluid-server`.
6. **Secrets stay in the kernel.** Tokens live only in the kernel's account store. A plugin gets
   credentials for one call; they never reach argv, env, logs or error bodies.
7. **Plugins are sandboxed by contract.** Process plugins speak the JSON-RPC stdio contract, WASM plugins
   the module ABI (`docs/contracts/`). Both are bounded (timeout, size, memory) and fail with typed errors.
8. **Fast is a feature.** Respect `docs/quality/performance.md`; a regression is a bug. No client-side
   graph recomputation, no N+1 requests, no unvirtualized large lists, no antd in the coding shell.
9. **The repository is the source of truth.** Tasks (`.claude/issues/`), plugins (`.fluid/plugins/`) and
   rules (`.structure/rules.toml`) are plain files. Caches go in gitignored `.fluid-coding/`.
10. **Agents are guests.** They connect through the Agent port (ACP) and MCP tool servers. Never build a
    second, private tool loop.
11. **Contracts before prose.** Wire types are Rust structs with serde; TypeScript types are generated; zod
    validates only untrusted input. Shared fixtures are tested on both sides.
12. **No `any`, no silent failure, no panics in request paths.** Use `Result`, typed errors, tracing.
13. **Small units.** React components ≤150 lines and ≤7 props, pure logic in `model.ts` with tests; Rust
    modules ≤300 lines.

## Layers

```
apps/web  →  pages  →  components  →  api  →  packages/contracts
crates/fluid-cli  →  fluid-server  →  fluid-index  →  fluid-core
```

Imports go downward only. `fluid-core` knows nothing about the web app, the server, Model or Structure.

## Definition of done

- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm test` and
  `pnpm -r typecheck` pass.
- New behaviour has a test at the lowest possible layer.
- `cargo check -p fluid-core --target wasm32-unknown-unknown` still builds when `fluid-core` changed.
- Performance-sensitive paths have a benchmark or a budget check.
- Contract changes update Rust, `packages/contracts`, fixtures and generated TypeScript.
- The PR is small and has a dogfood note: what was tried in fluid-coding itself.

## Commands

See the Commands section of [CLAUDE.md](./CLAUDE.md). Install the macOS app with
`bash scripts/install-local.sh`.

## Writing docs

- `STATUS.md`: what works, what is open, what is next. Keep it current.
- `docs/decisions/`: one decision per ADR, with context, decision, consequences.
- `docs/contracts/`: JSON examples and invariants, not marketing.
- `docs/design/`: shell and interaction specs.
