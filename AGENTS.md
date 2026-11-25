# AGENTS.md — rules for humans and AIs

Read [STATUS.md](./STATUS.md) first, then this file. Decisions that change a boundary become ADRs in
`docs/decisions/`.

## Non-negotiables

1. **Rust-first backend, FAF.** The workspace server, indexing, graph, impact, tags and MCP live in Rust.
   TypeScript is the presentation layer. Do not move domain logic into React to ship faster.
2. **One pure core.** `fluid-core` has no I/O, no async runtime, no filesystem, no process, no network.
   It must compile to native and `wasm32`. If a feature needs I/O, it belongs in `fluid-index` or
   `fluid-server`.
3. **Fast is a feature.** Respect the budgets in `docs/quality/performance.md`. A regression is a bug.
   No client-side graph recomputation, no N+1 requests, no unvirtualized large lists, no antd in the
   coding shell.
4. **The repository is the source of truth.** Tags, views, rules and config live in `.fluid/` and are
   plain files. Caches go in gitignored `.fluid-coding/`.
5. **Agents are guests.** Claude Code, opencode, Codex and Pharo MCP connect through `AgentPort` and the
   same MCP tools. Never build a second, private tool loop.
6. **Contracts before prose.** Wire types are Rust structs with serde. TypeScript types are generated.
   zod validates only untrusted input. Shared fixtures are tested on both sides.
7. **No `any`, no silent failure, no panics in request paths.** Use `Result`, typed errors, tracing.
8. **Small units.** ≤150 lines and ≤7 props per React component; pure logic in `model.ts` with tests.
   Rust modules ≤300 lines; split by responsibility.
9. **Modular, plugin-based extensions.** Agents, languages, narrative and editors are typed ports in
   `fluid-core` plus adapters in upper layers. A new capability adds a manifest, an implementation and
   a test; it does not add a special case in a route or a component.

## Layers

```
apps/web  →  pages  →  features  →  entities  →  packages  →  generated contracts
crates/fluid-server  →  fluid-index  →  fluid-core
crates/fluid-wasm    →  fluid-core
```

Imports go downward only. `fluid-core` knows nothing about the web app or the server.

## Definition of done

- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm test`,
  `pnpm -r typecheck` pass.
- New behaviour has a test at the lowest possible layer.
- The wasm target still builds when `fluid-core` changed: `cargo check -p fluid-core --target wasm32-unknown-unknown`.
- Performance-sensitive paths have a benchmark or a budget check.
- Contract changes update fixtures and generated TypeScript.
- The PR is small and has a dogfood note: what was tried in fluid-coding itself.

## Commands

```bash
pnpm install
pnpm dev
cargo run -p fluid-server
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo check -p fluid-core --target wasm32-unknown-unknown
pnpm -r typecheck
pnpm test
pnpm check:bundle
bash scripts/install-local.sh   # build and install the macOS app locally
```

## Writing docs

- `STATUS.md`: what works, what is next, blockers. Keep it current.
- `docs/decisions/`: one decision per ADR, with context, decision, consequences.
- `docs/contracts/`: JSON examples and invariants, not marketing.
- `docs/design/`: shell and interaction specs.
