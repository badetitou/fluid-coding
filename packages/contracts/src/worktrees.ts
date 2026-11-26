import { z } from 'zod';

// Mirrors the GET /api/worktrees response (crates/fluid-server/src/routes/worktrees.rs).
export const worktreeSchema = z.object({
  path: z.string(),
  branch: z.string().nullable(),
  ahead: z.number().int().nonnegative().nullable(),
  isMain: z.boolean(),
  taskKey: z.string().nullable(),
});
export type Worktree = z.infer<typeof worktreeSchema>;

export const worktreeListSchema = z.array(worktreeSchema);
