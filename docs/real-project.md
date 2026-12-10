# Working with a real project

A configured project turns the app from the demo fixture into your repositories: tasks from
`.claude/issues/*.md`, changes from git, and the code Model from `badetitou/model`. `fluid-index` is the
filesystem and git adapter; `AppState` uses it whenever a project is configured. With no configured project
the server loads `crates/fluid-server/fixtures/demo.json`, so first run, tests and smoke checks have a
workspace.

## Configure a project

Use **Setup** on first run (see [setup.md](./setup.md)), or write the definition yourself at
`<project-root>/.fluid-coding/project.json`:

```json
{
  "version": 1,
  "id": "atlas",
  "name": "Atlas",
  "repos": [
    { "key": "web", "path": "apps/web", "languages": ["typescript"] },
    { "key": "core", "path": "crates/core", "languages": ["rust"] }
  ],
  "activeRepo": "web",
  "settings": { "defaultTrust": "ask", "taskProviders": ["local"] }
}
```

Paths are relative to the workspace root and must stay inside their repository. `settings.taskProviders`
lists where tasks come from: an empty list or `local` loads `.claude/issues/*.md`; add `github` or `gitlab`
for forge issues. Languages are detected by Model; `repos[].languages` is only a hint.

## Run and see real data

```bash
pnpm dev            # web UI; VITE_API_MODE=server proxies /api to Rust
cargo run -p fluid-server
```

The Model is built in the background when the project is activated, so the server answers at once and the
Structure tabs report `indexing` until it is ready. `GET /api/health` exposes `dataSource` (`real` or
`demo`), `generation`, `projectId` and the indexer `warnings`; the status bar shows them, so a mock run is
never mistaken for work on real code.

### Connect GitHub or GitLab

The app embeds the public client ids of its GitHub and GitLab OAuth applications, so no environment
variable is needed: start the server and use the **Connect GitHub** or **Connect GitLab** button on the
Board, open the verification URL and approve the code. The token is stored outside the repository
([ADR-0021](./decisions/ADR-0021-forge-home-outside-workspace.md)) and the open issues of the active repo's
`origin` are loaded. Environment variables are only overrides, for a private OAuth application or a
self-managed GitLab instance (17.9+):

```bash
FLUID_GITHUB_CLIENT_ID=... cargo run -p fluid-server
FLUID_GITLAB_CLIENT_ID=... FLUID_GITLAB_URL=https://gitlab.example.com cargo run -p fluid-server
```

## Use a real agent

Agents are ACP commands behind the Agent port: pick a default agent in Settings (`opencode`, `claude-code`
or `codex` are built in). Open a task and use Start Work: it creates a worktree under
`.fluid-coding/worktrees/` and runs the agent there, never in your dirty checkout. Review the result in
Changes, then merge, open a pull request or discard. Proposed patches are applied deliberately from Home.

## Current limitations

- Git is required for Changes and Start Work; git's own error message reaches the user.
- Local task writes update the in-memory store; creation can write a real issue on a connected forge
  ([ADR-0023](./decisions/ADR-0023-forge-issue-creation.md)).
- SCIP indexing is off unless `FLUID_MODEL_SCIP` is set, so relations come from tree-sitter by name.
- Forge issues are read-only on the board; they can still generate a brief and start a worktree.
