import { z } from 'zod';

// Mirrors POST /api/branches/delete and GET /api/branches/delete-preview
// (crates/fluid-server/src/routes/branches.rs). The remote branch is never part of these shapes.
export const branchDeletePreviewSchema = z.object({
  branch: z.string().min(1),
  worktreePath: z.string().nullable(),
  uncommitted: z.array(z.string()),
  uncommittedCount: z.number().int().nonnegative(),
  unmerged: z.array(z.string()),
  unmergedCount: z.number().int().nonnegative(),
});
export type BranchDeletePreview = z.infer<typeof branchDeletePreviewSchema>;

export const branchDeletedSchema = z.object({
  branch: z.string().min(1),
  worktreeRemoved: z.boolean(),
});
export type BranchDeleted = z.infer<typeof branchDeletedSchema>;
