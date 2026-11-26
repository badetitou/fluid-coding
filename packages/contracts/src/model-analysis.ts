import { z } from 'zod';

// Wire shape of GET /api/model/analysis (Rust: fluid_index::ModelAnalysis + `generation`).
// Computed by the canonical model-analysis engine once per index generation; the client only renders.

export const modelAnalysisPath = '/model/analysis';

export const analysisDirectionSchema = z.enum(['Callers', 'Callees', 'Both']);

export const propagationRowSchema = z.object({
  key: z.string().min(1),
  distance: z.number().int().nonnegative(),
  direction: analysisDirectionSchema,
});
export type PropagationRow = z.infer<typeof propagationRowSchema>;

export const degreeRowSchema = z.object({
  key: z.string().min(1),
  name: z.string(),
  kind: z.string(),
  file: z.string().optional(),
  incoming: z.number().int().nonnegative(),
  outgoing: z.number().int().nonnegative(),
  total: z.number().int().nonnegative(),
});
export type DegreeRow = z.infer<typeof degreeRowSchema>;

export const unusedRowSchema = z.object({
  key: z.string().min(1),
  name: z.string(),
  kind: z.string(),
  file: z.string().optional(),
});
export type UnusedRow = z.infer<typeof unusedRowSchema>;

export const modelAnalysisSchema = z.object({
  generation: z.string().min(1),
  /**
   * Cyclic components of two or more entities (Calls + References), each sorted. Call edges are
   * resolved by name by the language providers, so these are leads to verify in the source.
   */
  cycles: z.array(z.array(z.string().min(1)).min(2)),
  /** Entities inside a multi-entity cycle. */
  cyclicEntities: z.number().int().nonnegative(),
  /** Entity keys with a self-edge: recursion, or a same-name call the provider cannot tell apart. */
  selfCalls: z.array(z.string().min(1)),
  selfCallCount: z.number().int().nonnegative(),
  /** Entity-level callers propagation from the changed symbols (entity hops, not cell hops). */
  propagation: z.array(propagationRowSchema),
  /** Highest fan-in plus fan-out first; capped server-side. */
  degrees: z.array(degreeRowSchema),
  /** Isolated source entities (no in/out edge), a lead for dead code; capped, see `unusedCount`. */
  unused: z.array(unusedRowSchema),
  unusedCount: z.number().int().nonnegative(),
  entityCount: z.number().int().nonnegative(),
  relationCount: z.number().int().nonnegative(),
  warnings: z.array(z.string()),
});
export type ModelAnalysis = z.infer<typeof modelAnalysisSchema>;

/**
 * Reference used for the signed delta. `review` is the target branch of an open PR/MR for the
 * current branch, `head` is the current commit when no forge review is known, `none` means no
 * baseline could be inspected (demo data, no git, failed read).
 */
export const analysisBaselineSchema = z.object({
  source: z.enum(['review', 'head', 'none']),
  ref: z.string().nullable(),
  note: z.string().nullable(),
});
export type AnalysisBaseline = z.infer<typeof analysisBaselineSchema>;

/** `current - baseline` for the analysis counters. Negative means fewer. */
export const analysisDeltaSchema = z.object({
  cycles: z.number().int(),
  cyclicEntities: z.number().int(),
  selfCalls: z.number().int(),
  isolated: z.number().int(),
  entities: z.number().int(),
  relations: z.number().int(),
});
export type AnalysisDelta = z.infer<typeof analysisDeltaSchema>;

/** The analysis plus its comparison baseline. The client never recomputes either side. */
export const modelAnalysisResponseSchema = modelAnalysisSchema.extend({
  baseline: analysisBaselineSchema,
  delta: analysisDeltaSchema.nullable(),
});
export type ModelAnalysisResponse = z.infer<typeof modelAnalysisResponseSchema>;
