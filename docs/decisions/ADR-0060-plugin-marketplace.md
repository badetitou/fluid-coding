# ADR-0060 — Plugin marketplace: a plain-file catalog, checksum-verified installs, `.fluid/plugins.json`

- Status: proposed
- Date: 2026-12-02
- Reset note: ADR-0059 is archived; review tabs are View plugins (ADR-0064).
- Deciders: Benoit (to validate)
- Relates to: ADR-0059 (review-tab plugins), AGENTS.md rules 4 (repository is the source of truth) and 6
  (contracts before prose)

## Context

Review tabs are plugins (ADR-0059): a project drops a `plugin.json` into `.fluid/plugins/<dir>/`. Users
need to find those plugins, install them and switch them off without copying files by hand. The
catalog has to stay plain files, so the repository stays the source of truth, and the server must never
write a plugin it has not verified.

## Decision

1. **Catalog format.** A JSON file (`fixtures/contracts/plugin-catalog.json`, zod `pluginCatalogSchema`,
   Rust `PluginCatalog`). `version` is the format version (`1`). Each entry has `id`, `version`,
   `description`, `source` (an `http(s)` URL of the plugin's `plugin.json`) and `checksum` (lowercase
   hex SHA-256 of the bytes at `source`). Ids follow the manifest rule; duplicates are refused.
2. **Where the catalog comes from.** `.fluid/plugins.json` (`catalogUrl`) names it. The project commits
   that file, so the team chooses the catalog. A project with no `catalogUrl` shows an empty marketplace.
3. **Install.** `fluid-server` fetches the catalog and the manifest with a timeout, a redirect limit and a
   size cap. It checks the manifest's SHA-256 against the catalog, then checks that its `id` and `version`
   match the entry, then writes `.fluid/plugins/<id>/plugin.json` through a temp file. Nothing is written
   before every check passes. Re-installing a newer catalog version updates the plugin; there is no
   automatic update.
4. **Enable and disable.** `.fluid/plugins.json` (`disabled`, sorted ids) records the switch. A plugin is
   enabled unless listed there. Review tabs skip disabled plugins. Enable and disable need only the local
   install, so they work while the catalog is offline.
5. **Per-plugin options.** `.fluid/plugins.json` (`pluginSettings`) holds each plugin's project options,
   keyed by plugin id. Unknown ids or fields are refused like every other field of the file. Absent options
   use their defaults, so an older file parses unchanged. Structure's `showAllNodes` (default `false`) is
   the first entry; storing it does not change how the graph is computed yet.
6. **Typed errors.** Every refusal is a `MarketplaceErrorCode` (`notConfigured`, `catalogUnavailable`,
   `invalidCatalog`, `notInCatalog`, `downloadFailed`, `checksumMismatch`, `invalidManifest`,
   `manifestMismatch`, `notInstalled`, `required`, `invalidSettings`, `io`) with a status and the wire `code`.
7. **Routes.** `GET /api/plugins/marketplace`, `GET|PUT /api/plugins/settings`,
   `POST /api/plugins/{id}/install|enable|disable`. The web page at `/plugins` lists, installs and toggles
   plugins; the marketplace view carries the per-plugin options.

## Consequences

- The server now makes outbound HTTP requests to the catalog URL the project names. The URL is in a
  committed file, and it is only read when the marketplace is opened or an install starts.
- The checksum proves the manifest matches the catalog; it does not prove the catalog is trustworthy.
  Trust in the catalog is trust in the URL the project committed.
- A manifest is data (a renderer kind and capabilities), not code, so an installed plugin runs no
  third-party code (as ADR-0059).
- Out of scope: publishing, monetization, forge or other plugin kinds, auto-updates, uninstall.
