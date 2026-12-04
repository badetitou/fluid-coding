# fluid-coding — notes for Claude

A harness to manage projects while coding with AI agents, centred on code review with static analysis and
AI review, plus the user workflow (feedback, design, fluid animation). Rust workspace backend
(`crates/`), React/TypeScript web UI (`apps/web`), macOS app shell (`crates/fluid-cli`).

Read `AGENTS.md` (non-negotiable rules, layers, definition of done) and `STATUS.md` (what works, what is next)
before any change. Boundary changes become an ADR in `docs/decisions/`.

## Commands

- `cargo test --workspace` — Rust tests
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` — lint, format
- `cargo check -p fluid-core --target wasm32-unknown-unknown` — required when `fluid-core` changed
- `pnpm -r typecheck` and `pnpm test` — web and contracts
- `node scripts/check-bundle.mjs` — bundle budget (needs `pnpm build` first)
- `pnpm contracts:gen` — regenerate the ts-rs TypeScript types; CI rejects drift
- `cargo bench -p fluid-index --bench structure_matrix` — Structure budget
- `bash fixtures/wasm/build.sh` — rebuild the reference WASM plugin
- `pnpm dev` (web) · `cargo run -p fluid-server` (API) · `bash scripts/install-local.sh` (macOS app)

## Map

- `crates/fluid-core` — pure domain: the six port traits, manifests, registry, wire types, tasks, sessions
  (no I/O, no async, must compile to wasm32)
- `crates/fluid-index` — the git runner, `ModelIndex` (badetitou/model), Structure analysis, task files
  (I/O lives here)
- `crates/fluid-server` — axum routes, app state, registry build, ACP runs, forge, marketplace, and the
  process (`process_plugin/`) and wasm (`wasm_plugin/`) runtimes; ≤300 lines per module
- `crates/fluid-cli` — native macOS shell with embedded web assets
- `packages/contracts` — generated and zod contracts; shared fixtures in `fixtures/contracts/`
- `apps/web/src` — `pages/`, `components/`, `api/` (typed client), `themes/`, `styles.css`
- `docs/architecture.md` — the kernel; `docs/contracts/` — wire, process and wasm plugin contracts;
  `docs/decisions/` — ADRs in force (`archive/` is history); `docs/design/` — shell and page specs;
  `docs/quality/performance.md` — budgets

## Rules

1. Domain logic stays in Rust; React renders and calls the API. No client-side graph recomputation.
2. Contract changes update the Rust structs, `packages/contracts`, fixtures, and both sides' tests.
3. No `any`, no panics in request paths, no silent failure: `Result`, typed errors, tracing.
4. React components ≤150 lines and ≤7 props; pure logic in `model.ts` with tests. No antd in the coding shell.
5. Performance-sensitive paths carry a benchmark or budget check; a regression is a bug.
6. Repository files are the source of truth: `.fluid/` (tags, views) and `.claude/issues/`; caches go in `.fluid-coding/`.
7. Agents connect through `AgentPort` and MCP tools; never add a private tool loop.
8. Issues and PRs in English. No Claude attribution in commits or PRs.

## Workflow

- Team, GitHub project and retro history: `.claude/team.md`.
- Start a task with `task-prep`; one issue → one minimal PR (`github-flow`). Each PR has a dogfood note.
- UI work goes through the `designer` agent, then `adversarial-reviewer` before merge.
- Parallel task branches go through `review-team` before merge.
