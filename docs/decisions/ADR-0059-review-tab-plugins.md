# ADR-0059 — Review tabs are plugins: a `ReviewTab` port and `.fluid/plugins/` manifests

- Status: proposed
- Date: 2026-12-02
- Deciders: Benoit (to validate)
- Relates to: ADR-0043 (one review page), ADR-0056 (review starts on the task), AGENTS.md rule 9

## Context

The review page had a fixed list of tabs (`reviewTabs` in `navModel.ts`) and one route per tab in
`App.tsx`. AGENTS.md rule 9 asks for typed ports in `fluid-core` plus adapters, so that a new
capability is a manifest, an implementation and a test, not a special case in a route or component.

## Decision

1. `fluid-core` `plugins/review_tab/` defines the pure `ReviewTab` port and `ReviewTabManifest`
   (`id`, `version`, `title`, `kind`, `capabilities`). `kind` names the web renderer
   (`changes` · `structure` · `structure-graph` · `session-analysis`); each kind requires one capability
   (`diff:read` · `model:analysis` · `sessions:read`; `structure` and `structure-graph` require `model:analysis`). Validation returns a typed
   `ReviewTabErrorCode`, never a panic.
2. Built-in tabs (Changes, Structure, Session analysis) implement the port. Structure, the model
   analysis, is the first one shipped through it. Ids keep the old URLs (`/review/analysis`).
3. Project plugins are `.fluid/plugins/<dir>/plugin.json`, read by `fluid-index` (sorted, at most
   64 KiB each) and merged purely by `ReviewTabCatalog::build`: built-ins first, then project
   plugins. An unreadable, invalid or duplicate-id plugin is listed in `errors`, logged, and the
   other tabs still load.
4. `GET /api/review/tabs` returns the catalog (`fixtures/contracts/review-tabs.json`, zod
   `reviewTabCatalogSchema`). The web renders the tab bar and `/review/:tab` from it, with one lazy
   renderer per kind; an unknown id redirects to the first tab.

## Consequences

- A new review tab using an existing renderer is only a manifest file. A new renderer is a new
  `kind`: one enum value on both sides, one renderer and its test.
- No third-party code runs: a project plugin picks an existing renderer. Marketplace, install and
  sandboxing are out of scope.
- The review tab bar waits for one small request before it shows.
