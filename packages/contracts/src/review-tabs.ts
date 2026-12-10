import { z } from 'zod';
import { pluginRefusalSchema, pluginSourceSchema } from './plugin-registry';

// Wire shape owned by `fluid-core` (`plugins/view.rs`): the review bar is the registry's View
// plugins of slot `review.tab` (ADR-0064 R4e); validated at the web boundary.

/** The renderer a View uses; the web keeps one renderer per kind. */
export const reviewTabKindSchema = z.enum([
  'changes',
  'session-analysis',
  'structure-matrix',
  'structure-graph',
  'architectural-map',
  'plugin-result',
]);
export type ReviewTabKind = z.infer<typeof reviewTabKindSchema>;

/** What a View reads: one result of an analysis, or a kernel source. */
export const viewBindingSchema = z.union([
  z.object({ analysis: z.string(), result: z.string() }),
  z.object({ source: z.enum(['diff', 'sessions']) }),
]);
export type ViewBinding = z.infer<typeof viewBindingSchema>;

/** One tab of the review bar. An unbound one carries no renderer and says why. */
export const reviewTabSchema = z.object({
  id: z.string().regex(/^[a-z0-9][a-z0-9-]{0,39}$/),
  title: z.string().min(1),
  version: z.string().min(1),
  source: pluginSourceSchema,
  bound: z.boolean(),
  /** The analysis it reads runs only when the reviewer asks: the tab shows an idle state and a Run action. */
  onDemand: z.boolean().optional(),
  renderer: reviewTabKindSchema.optional(),
  binding: viewBindingSchema.optional(),
  unboundReason: z.string().optional(),
});
export type ReviewTabEntry = z.infer<typeof reviewTabSchema>;

/** `GET /api/review/tabs`: the registry's `review.tab` Views in order, then refused manifests. */
export const reviewTabCatalogSchema = z.object({
  tabs: z.array(reviewTabSchema),
  errors: z.array(pluginRefusalSchema).default([]),
});
export type ReviewTabCatalog = z.infer<typeof reviewTabCatalogSchema>;
