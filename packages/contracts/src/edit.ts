import { z } from 'zod';
import { repoKeySchema } from './project';
import { trustModeSchema } from './trust';

// Wire shapes mirror `fluid_core::plugins::edit` and `plugins::agent::TrustMode`.
// Rust owns the domain; zod validates the untrusted web/agent boundary.

export { trustModeSchema, type TrustMode } from './trust';

export const patchHunkSchema = z.object({
  oldStart: z.number().int().positive(),
  oldLines: z.array(z.string()).default([]),
  newLines: z.array(z.string()).default([]),
});
export type PatchHunk = z.infer<typeof patchHunkSchema>;

export const filePatchSchema = z.object({
  path: z.string().min(1),
  hunks: z.array(patchHunkSchema).default([]),
  after: z.string().optional(),
  // Absent means the active repo of the project.
  repo: repoKeySchema.optional(),
});
export type FilePatch = z.infer<typeof filePatchSchema>;

export const patchProposalSchema = z.object({
  id: z.string().default(''),
  taskKey: z.string().min(1),
  summary: z.string().min(1),
  files: z.array(filePatchSchema).min(1),
});
export type PatchProposal = z.infer<typeof patchProposalSchema>;

export const editListSchema = z.array(patchProposalSchema);
export type EditList = z.infer<typeof editListSchema>;

export const applyEditRequestSchema = z.object({
  trust: trustModeSchema.default('task'),
});
export type ApplyEditRequest = z.infer<typeof applyEditRequestSchema>;

export const applyEditResultSchema = z.object({
  files: z.array(z.string().min(1)),
  repo: repoKeySchema.optional(),
  repos: z.record(z.string(), repoKeySchema).default({}),
});
export type ApplyEditResult = z.infer<typeof applyEditResultSchema>;

export const editErrorSchema = z.object({ error: z.string() });
export type EditError = z.infer<typeof editErrorSchema>;
