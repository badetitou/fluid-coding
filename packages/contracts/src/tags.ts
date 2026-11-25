import { z } from 'zod';
import { entityKindSchema } from './code-graph';

// Tags are durable annotations stored in the repository under .fluid/tags/.
// They are the human/agent layer on top of the provider's classification.

export const tagValueSchema = z.union([z.string().min(1), z.array(z.string().min(1))]);
export type TagValue = z.infer<typeof tagValueSchema>;

export const tagTargetSchema = z.object({
  /** Stable provider key: SCIP, Pharo `<package>/<Class>#<selector>`, or a file key. */
  key: z.string().min(1),
  kind: entityKindSchema,
  name: z.string().min(1),
  file: z.string().optional(),
});
export type TagTarget = z.infer<typeof tagTargetSchema>;

export const tagProvenanceSchema = z.object({
  by: z.enum(['human', 'agent', 'rule', 'import']),
  author: z.string().optional(),
  model: z.string().optional(),
  at: z.string().min(1), // ISO 8601
  confidence: z.number().min(0).max(1).optional(),
});
export type TagProvenance = z.infer<typeof tagProvenanceSchema>;

export const tagStatusSchema = z.enum(['accepted', 'proposed', 'rejected']);
export type TagStatus = z.infer<typeof tagStatusSchema>;

export const tagAssignmentSchema = z.object({
  version: z.literal(1),
  /** Stable file id, e.g. a hash of the target key. */
  id: z.string().min(1),
  target: tagTargetSchema,
  tags: z.record(z.string(), tagValueSchema),
  note: z.string().optional(),
  provenance: tagProvenanceSchema,
  status: tagStatusSchema.default('accepted'),
});
export type TagAssignment = z.infer<typeof tagAssignmentSchema>;

export const taxonomyKindSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  multi: z.boolean().default(false),
  free: z.boolean().default(false),
  values: z.array(z.string().min(1)).default([]),
  color: z.string().optional(),
});
export type TaxonomyKind = z.infer<typeof taxonomyKindSchema>;

export const taxonomySchema = z.object({
  version: z.literal(1),
  kinds: z.array(taxonomyKindSchema),
});
export type Taxonomy = z.infer<typeof taxonomySchema>;

/** The path of a tag file inside the workspace. */
export const tagFilePath = (id: string): string => `.fluid/tags/${id}.json`;
