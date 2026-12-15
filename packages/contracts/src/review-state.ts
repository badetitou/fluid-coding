import { z } from 'zod';

// Mirrors GET/PUT /api/review/state (crates/fluid-server/src/routes/review_state.rs, ADR-0065).
export const reviewKeySchema = z.object({
  project: z.string(),
  repo: z.string(),
  base: z.string(),
  branch: z.string(),
});

export const markKindSchema = z.enum(['viewed', 'skimmed']);
export type MarkKind = z.infer<typeof markKindSchema>;

export const reviewStatusSchema = z.enum(['unviewed', 'viewed', 'skimmed', 'changed']);
export type ReviewStatus = z.infer<typeof reviewStatusSchema>;

const count = z.number().int().nonnegative();

export const reviewTotalsSchema = z.object({
  files: count,
  unviewed: count,
  viewed: count,
  skimmed: count,
  changed: count,
});

export const reviewFileSchema = z.object({
  path: z.string().min(1),
  status: reviewStatusSchema,
  kind: markKindSchema.nullable(),
  // The file's current sha256 (lowercase hex); null when the change deleted it.
  hash: z.string().nullable(),
  markedAt: z.string().nullable(),
  headAtMark: z.string().nullable(),
  // The path the mark was made on, when it followed an exact file move (ADR-0065, ADR-0086).
  movedFrom: z.string().optional(),
});

export const reviewOrphanSchema = z.object({
  path: z.string().min(1),
  kind: markKindSchema,
  markedAt: z.string(),
});

const statusCountsShape = {
  total: count,
  unviewed: count,
  viewed: count,
  skimmed: count,
  changed: count,
};

export const reviewRollupsSchema = z.object({
  layers: z.array(z.object({ layer: z.string(), ...statusCountsShape })),
  cells: z.array(z.object({ layer: z.string(), cell: z.string(), ...statusCountsShape })),
});

export const reviewStateResponseSchema = z.object({
  version: z.literal(1),
  key: reviewKeySchema,
  revision: count,
  recovered: z.boolean(),
  totals: reviewTotalsSchema,
  files: z.array(reviewFileSchema),
  orphans: z.array(reviewOrphanSchema),
  // null while Structure is not computed.
  rollups: reviewRollupsSchema.nullable(),
});
export type ReviewStateResponse = z.infer<typeof reviewStateResponseSchema>;

// The client never sends a hash or a time: the server stamps both.
export const reviewStateOpSchema = z.discriminatedUnion('op', [
  z.object({ op: z.literal('mark'), path: z.string().min(1), kind: markKindSchema }).strict(),
  z.object({ op: z.literal('clear'), path: z.string().min(1) }).strict(),
]);
export type ReviewStateOp = z.infer<typeof reviewStateOpSchema>;

export const reviewStateRequestSchema = z
  .object({ ifRevision: count.optional(), ops: z.array(reviewStateOpSchema) })
  .strict();
export type ReviewStateRequest = z.infer<typeof reviewStateRequestSchema>;

// 409 revision_conflict: the error shape plus the current state.
export const reviewRevisionConflictSchema = z.object({
  error: z.string(),
  code: z.literal('revision_conflict'),
  state: reviewStateResponseSchema,
});
