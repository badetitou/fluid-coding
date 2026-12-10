import { z } from 'zod';
import type { InspectResponse } from './generated';

// Wire shape of GET /api/inspect?key=<entity key> (ADR-0067). The Rust structs in fluid-core
// (inspect_view.rs) are the source; ts-rs generates the declarations in ./generated. A section's `data`
// is one of the ADR-0066 display shapes and is validated by the plugin-result renderer, not here.

export const inspectSectionStateSchema = z.enum(['ready', 'failed', 'unsupported']);

export const inspectHeaderSchema = z.object({
  key: z.string().min(1),
  name: z.string(),
  kind: z.string(),
  container: z.array(z.string()),
  file: z.string().optional(),
  line: z.number().int().positive().optional(),
});

export const inspectSectionSchema = z.object({
  id: z.string().min(1),
  title: z.string(),
  source: z.string().min(1),
  state: inspectSectionStateSchema,
  problem: z.object({ code: z.string().min(1), message: z.string() }).optional(),
  data: z.unknown(),
});

export const inspectResponseSchema = z.object({
  header: inspectHeaderSchema,
  sections: z.array(inspectSectionSchema),
  generation: z.string(),
});

export type { InspectResponse };
