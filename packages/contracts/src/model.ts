import { z } from 'zod';
import type { ModelAnalysis, ModelEntityRef, ModelStatus } from './generated';

// Wire shapes of /api/model/*. The Rust structs in fluid-core are the source (ts-rs generates the
// declarations in ./generated); these schemas validate what the server sends and must stay assignable
// to those declarations.

const count = z.number().int().nonnegative();

export const modelStateSchema = z.enum(['indexing', 'ready', 'failed']);

export const modelStatusSchema = z.object({
  state: modelStateSchema,
  generation: z.string(),
  errorCode: z.string().optional(),
  error: z.string().optional(),
  languages: z.array(z.string()),
  entities: count,
  relations: count,
  buildMs: count,
  updateMs: count.optional(),
}) satisfies z.ZodType<ModelStatus>;

export const modelEntityRefSchema = z.object({
  key: z.string().min(1),
  name: z.string(),
  kind: z.string(),
  file: z.string().optional(),
}) satisfies z.ZodType<ModelEntityRef>;

export const modelAnalysisSchema = z.object({
  generation: z.string(),
  entities: count,
  relations: count,
  cycles: z.object({
    count,
    cyclicEntities: count,
    selfLoopCount: count,
    components: z.array(z.array(modelEntityRefSchema)),
  }),
  topDegrees: z.array(
    z.object({ entity: modelEntityRefSchema, incoming: count, outgoing: count }),
  ),
  unused: z.object({ total: count, items: z.array(modelEntityRefSchema) }),
}) satisfies z.ZodType<ModelAnalysis>;

export type { ModelAnalysis, ModelStatus } from './generated';
