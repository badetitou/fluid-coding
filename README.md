# fluid-coding

**The understanding and review surface for agent-driven coding.**

A local-first workbench for coding with AI agents: tasks, per-task worktrees, review of what the agents
changed, and session analysis — with the agents you already use plugged in, not replaced.

## Features

- **Task workflow**: describe a goal in chat, validate the proposed issue, start work in an isolated
  worktree, review the result, then merge, open a pull request or discard. One board for local Markdown
  issues, GitHub issues and GitLab work items.
- **Agents over ACP**: `opencode`, Claude Code and Codex are built-in; any ACP command is an agent. Explicit
  trust modes gate writes, and every apply has a checkpoint you can restore.
- **Review**: Changes, session analysis, and the Structure matrix and graph, computed in Rust from one
  [`badetitou/model`](https://github.com/badetitou/model) Model. Review tabs are plugins.
- **Plugins**: a kernel with six ports (Workspace, Analysis, View, Agent, Forge, Tools). Add an agent, an
  analysis (process or WASM), a forge or an MCP tool server from the marketplace. See
  [docs/architecture.md](./docs/architecture.md).

```bash
pnpm install
pnpm dev            # web on http://127.0.0.1:4100 (mock data)
cargo run -p fluid-server   # Rust API on http://127.0.0.1:4200
VITE_API_MODE=server pnpm dev  # web on :4100, /api proxied to :4200
```

The local API refuses foreign `Host` and `Origin` headers ([ADR-0030](docs/decisions/ADR-0030-local-api-origin-policy.md)).
The Vite proxy rewrites `Host` to the API's, so proxied GETs work. Browser writes from the dev UI carry
`Origin: http://127.0.0.1:4100` and get 403 unless the server allows it:

```bash
FLUID_DEV_ORIGINS=http://127.0.0.1:4100,http://localhost:4100 cargo run -p fluid-server
```

Status and the current slice are in [STATUS.md](./STATUS.md). Architecture rules for contributors and
AI agents are in [AGENTS.md](./AGENTS.md).

## Install the app on macOS

The local-first app bundles the built web assets and the Rust server in one binary; it serves on
`127.0.0.1` and opens a native macOS window hosting the UI in WKWebView. No sudo, no network, no
Electron/Tauri. Non-macOS builds fall back to the default browser. macOS Edit shortcuts
(⌘C/⌘V/⌘X/⌘A/⌘Z) work in app inputs thanks to the native Edit menu.

```bash
bash scripts/install-local.sh        # builds, then copies to ~/Applications
open "$HOME/Applications/fluid-coding.app"
```

After `scripts/install-local.sh`, `fluid .` opens the project in the current directory (add the
printed bin dir to `PATH` if needed). `fluid-coding ~/dev/my-project` binds the app to that real
local project; first run opens the “Connect this project” screen, with the detected root already
filled in.

`INSTALL_DIR=/somewhere bash scripts/install-local.sh` changes the destination. To build the bundle
without installing, run `bash scripts/build-app.sh` and open `dist/fluid-coding.app`. The bundle is
re-signed after assembly; set `FLUID_SIGN_IDENTITY="Developer ID Application: ..."` to sign it with a
real certificate instead. The binary also accepts `--port 4321`, `--no-open`, `--print-url` and
`--help`; `--no-open` and `--print-url` keep it headless for smoke tests, with no native window.

Terminal-only alternative: `cargo install --path crates/fluid-cli --force` installs `fluid-coding`
in your Cargo bin directory (the web assets must already be built with
`pnpm --filter @fluid-coding/web build` before that command).

## Private prereleases

The repository is private. Testers with access can download the macOS arm64 `.app` archive from the
[GitHub Releases](https://github.com/badetitou/fluid-coding/releases) page. The first published build
is [v0.1.0-alpha.2](https://github.com/badetitou/fluid-coding/releases/tag/v0.1.0-alpha.2); the direct
archive is `fluid-coding-v0.1.0-alpha.2-macos-arm64.zip`. Bundles are ad-hoc signed so their code
signature is valid, but they are not notarized: a browser download is quarantined. After moving the
app to `/Applications`, clear that attribute once:

```bash
xattr -cr /Applications/fluid-coding.app
open /Applications/fluid-coding.app
```

Short demo reels are parked in [`demo/`](./demo/README.md) and are not shown on the site yet.
The showcase vitrine is live at https://badetitou.github.io/fluid-coding-site/.

To cut a prerelease, run the full gate, then push a `v*` tag:

```bash
git tag -a v0.1.0-alpha.2 -m "fluid-coding prerelease"
git push origin v0.1.0-alpha.2
```

[`.github/workflows/release.yml`](./.github/workflows/release.yml) builds the web app, embeds it in the
Rust binary, smoke-tests `/api/health`, zips `fluid-coding.app`, publishes a prerelease with checksums,
and writes the tag version into `Info.plist`. Intel builds are not shipped.

## Layout

```
apps/web/          React shell (TypeScript, no business logic)
crates/fluid-cli/  Installable app shell with embedded web assets
crates/fluid-core/ Pure Rust domain: port traits, manifests, registry, tasks, sessions
crates/fluid-index/ Git runner, Model index, Structure analysis (I/O)
crates/fluid-server/ Axum HTTP/SSE server, plugin runtimes (process, wasm)
docs/              architecture, ADRs in force, contracts, design
packages/contracts/ generated TS types + boundary schemas
```

## Commands

```bash
pnpm -r typecheck
pnpm test
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
node scripts/check-bundle.mjs    # after pnpm build
```

## Performance

FAF is a rule: **Fast as Fuck**. Budgets are in [docs/quality/performance.md](./docs/quality/performance.md)
and are release gates. Rust owns the hot path. The browser never recomputes graph semantics.
