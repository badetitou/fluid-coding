import { z } from 'zod';

// Wire shapes owned by `fluid-core` (`plugins/marketplace/`); validated at the web boundary.

const pluginIdSchema = z.string().regex(/^[a-z0-9][a-z0-9-]{0,39}$/);
/** A built-in plugin id: an installed-style id, optionally `kind:name` (`forge:github`). */
const switchIdSchema = z.string().regex(/^[a-z0-9][a-z0-9-]{0,39}(:[a-z0-9][a-z0-9-]{0,39})?$/);

const versionSchema = z.string().regex(/^\d+\.\d+\.\d+$/);

/** One plugin in the catalog: the JSON index the project's `.fluid/plugins.json` points at. */
export const pluginCatalogEntrySchema = z.object({
  id: pluginIdSchema,
  version: versionSchema,
  description: z.string().min(1).max(240),
  source: z.string().regex(/^https?:\/\/\S+$/),
  checksum: z.string().regex(/^[0-9a-f]{64}$/),
});
export type PluginCatalogEntry = z.infer<typeof pluginCatalogEntrySchema>;

/** The catalog file. `version` is the format version; only `1` exists. */
export const pluginCatalogSchema = z.object({
  version: z.literal(1),
  plugins: z.array(pluginCatalogEntrySchema),
});
export type PluginCatalog = z.infer<typeof pluginCatalogSchema>;

/** A catalog plugin with this project's state: installed, its version, and whether it is on. */
export const marketplacePluginSchema = pluginCatalogEntrySchema.extend({
  installed: z.boolean(),
  installedVersion: versionSchema.nullable(),
  enabled: z.boolean(),
});
export type MarketplacePlugin = z.infer<typeof marketplacePluginSchema>;

/** A plugin that ships with fluid-coding. `required` ones (the Workspace port) cannot be switched off. */
export const builtinPluginSchema = z.object({
  id: switchIdSchema,
  label: z.string(),
  kind: z.enum(['workspace', 'analysis', 'view', 'agent', 'forge', 'tools']),
  version: z.string(),
  enabled: z.boolean(),
  required: z.boolean(),
});
export type BuiltinPlugin = z.infer<typeof builtinPluginSchema>;

/** Structure's project options. Absent `showAllNodes` means the graph stays capped. */
export const structurePluginSettingsSchema = z.object({
  showAllNodes: z.boolean().default(false),
});
export type StructurePluginSettings = z.infer<typeof structurePluginSettingsSchema>;

/** Per-plugin options stored in `.fluid/plugins.json`; absent entries use their defaults. */
export const perPluginSettingsSchema = z.object({
  structure: structurePluginSettingsSchema.default({ showAllNodes: false }),
});
export type PerPluginSettings = z.infer<typeof perPluginSettingsSchema>;

/** `GET /api/plugins/marketplace`. `catalogUrl` is null when the project names no catalog. */
export const marketplaceViewSchema = z.object({
  catalogUrl: z.string().nullable(),
  plugins: z.array(marketplacePluginSchema),
  builtins: z.array(builtinPluginSchema).default([]),
  pluginSettings: perPluginSettingsSchema.default({ structure: { showAllNodes: false } }),
});
export type MarketplaceView = z.infer<typeof marketplaceViewSchema>;

/** Why a marketplace action failed; the wire `code` of a refused request. */
export const marketplaceErrorCodeSchema = z.enum([
  'notConfigured',
  'catalogUnavailable',
  'invalidCatalog',
  'notInCatalog',
  'downloadFailed',
  'checksumMismatch',
  'invalidManifest',
  'manifestMismatch',
  'notInstalled',
  'required',
  'invalidSettings',
  'io',
]);
export type MarketplaceErrorCode = z.infer<typeof marketplaceErrorCodeSchema>;

/** `POST /api/plugins/{id}/enable|disable`: the plugin and its new state. */
export const pluginToggleSchema = z.object({
  id: switchIdSchema,
  enabled: z.boolean(),
});
export type PluginToggle = z.infer<typeof pluginToggleSchema>;
