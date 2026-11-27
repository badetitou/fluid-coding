import { z } from 'zod';

// Mirrors GET/POST /api/review (crates/fluid-server/src/routes/review.rs).
export const reviewTargetSchema = z.object({
  branch: z.string().min(1),
  path: z.string().min(1),
  base: z.string().min(1),
  taskKey: z.string().nullable(),
});
export type ReviewTarget = z.infer<typeof reviewTargetSchema>;

export const reviewOptionKindSchema = z.enum(['main', 'task', 'worktree', 'branch']);
export type ReviewOptionKind = z.infer<typeof reviewOptionKindSchema>;

export const reviewOptionSchema = z.object({
  branch: z.string().min(1),
  kind: reviewOptionKindSchema,
  path: z.string().nullable(),
  taskKey: z.string().nullable(),
  ahead: z.number().int().nonnegative().nullable(),
  current: z.boolean(),
  // Why the branch cannot be deleted from the selector (base branch, main checkout); null when it can.
  deleteBlocker: z.string().nullable(),
});
export type ReviewOption = z.infer<typeof reviewOptionSchema>;

export const reviewStateSchema = z.object({
  active: reviewTargetSchema.nullable(),
  options: z.array(reviewOptionSchema),
});
export type ReviewState = z.infer<typeof reviewStateSchema>;
