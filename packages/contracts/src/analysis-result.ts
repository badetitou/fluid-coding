import { z } from 'zod';

// Wire shape of `GET /api/analysis/{id}/{result}` for an installed process plugin (ADR-0064 R4g;
// docs/contracts/process-plugins.md). The Rust struct is `PluginResult` in fluid-core. `data` is the
// plugin's own; the kernel does not interpret it.

// `idle` and `running` are only the states of an on-demand analysis (the AI review of #319): it runs when
// the reviewer asks, so until then its answer is `idle` with an `onDemandIdleSchema` as data.
export const analysisStateSchema = z.enum(['indexing', 'ready', 'unsupported', 'failed', 'idle', 'running']);
export type AnalysisState = z.infer<typeof analysisStateSchema>;

/** The `data` of an `idle` or `running` result: what the reviewer needs to know before asking. */
export const onDemandIdleSchema = z.object({
  agent: z.string().nullable(),
  notice: z.string().min(1),
  limits: z.array(z.object({ label: z.string().min(1), value: z.string().min(1) })),
});
export type OnDemandIdle = z.infer<typeof onDemandIdleSchema>;

export const pluginResultSchema = z.object({
  state: analysisStateSchema,
  data: z.unknown(),
});
export type PluginResult = z.infer<typeof pluginResultSchema>;

// Optional display shapes of `PluginResult.data` (docs/contracts/process-plugins.md, "Display
// shapes"). The `plugin-result` renderer draws a `metrics` or `table` shape as such and anything
// else, or a malformed shape, as a bounded JSON tree. Extra keys are allowed and kept in the tree.
// Shared fixture: `fixtures/contracts/plugin-result-views.json`.

/** What the renderer draws at most; beyond it the page says how much was left out. */
export const PLUGIN_VIEW_LIMITS = {
  metricItems: 100,
  tableRows: 5000,
  tableColumns: 30,
  treeDepth: 6,
  treeEntries: 200,
  // ADR-0066 review shapes; beyond them the renderer cuts and says "Showing the first N of M".
  groupLayers: 20,
  groupCells: 500,
  groupFiles: 200,
  annotations: 5000,
  annotationsPerFile: 200,
  findings: 2000,
  findingsPerRule: 30,
  labelChars: 80,
  detailChars: 500,
  ruleSummaryChars: 120,
} as const;

/** One table cell: a scalar. Nested values belong in the JSON tree. */
export const pluginCellSchema = z.union([z.string(), z.number(), z.boolean(), z.null()]);
export type PluginCell = z.infer<typeof pluginCellSchema>;

export const pluginMetricsSchema = z.object({
  view: z.literal('metrics'),
  items: z.array(
    z.object({
      label: z.string().min(1),
      value: z.union([z.string(), z.number()]),
      unit: z.string().optional(),
    }),
  ),
});
export type PluginMetrics = z.infer<typeof pluginMetricsSchema>;

export const pluginTableSchema = z
  .object({
    view: z.literal('table'),
    columns: z.array(z.string()).min(1),
    rows: z.array(z.array(pluginCellSchema)),
  })
  .refine((table) => table.rows.every((row) => row.length === table.columns.length), {
    message: 'every row must have one cell per column',
  });
export type PluginTable = z.infer<typeof pluginTableSchema>;
