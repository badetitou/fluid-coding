import { z } from 'zod';

// Wire shape of `GET /api/analysis/{id}/{result}` for an installed process plugin (ADR-0064 R4g;
// docs/contracts/process-plugins.md). The Rust struct is `PluginResult` in fluid-core. `data` is the
// plugin's own; the kernel does not interpret it.

export const analysisStateSchema = z.enum(['indexing', 'ready', 'unsupported', 'failed']);
export type AnalysisState = z.infer<typeof analysisStateSchema>;

export const pluginResultSchema = z.object({
  state: analysisStateSchema,
  data: z.unknown(),
});
export type PluginResult = z.infer<typeof pluginResultSchema>;
