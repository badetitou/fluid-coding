import { z } from 'zod';
import { repoKeySchema } from './project';

// Wire shapes mirror `fluid_core::plugins::edit` and `plugins::agent::TrustMode`.
// Rust owns the domain; zod validates the untrusted web/agent boundary.

export const trustModeSchema = z.enum(['propose', 'edit', 'auto']);
export type TrustMode = z.infer<typeof trustModeSchema>;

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
  baseCheckpoint: z.string().optional(),
});
export type PatchProposal = z.infer<typeof patchProposalSchema>;

export const proposeEditRequestSchema = patchProposalSchema;
export type ProposeEditRequest = z.infer<typeof proposeEditRequestSchema>;

export const editListSchema = z.array(patchProposalSchema);
export type EditList = z.infer<typeof editListSchema>;

export const applyEditRequestSchema = z.object({
  trust: trustModeSchema.default('propose'),
});
export type ApplyEditRequest = z.infer<typeof applyEditRequestSchema>;

export const applyEditResultSchema = z.object({
  checkpointId: z.string().min(1),
  files: z.array(z.string().min(1)),
  repo: repoKeySchema.optional(),
  repos: z.record(z.string(), repoKeySchema).default({}),
});
export type ApplyEditResult = z.infer<typeof applyEditResultSchema>;

export const checkpointSummarySchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  createdAt: z.string().min(1),
  files: z.array(z.string().min(1)),
  repo: repoKeySchema.optional(),
  fileRepos: z.record(z.string(), repoKeySchema).default({}),
});
export type CheckpointSummary = z.infer<typeof checkpointSummarySchema>;

export const checkpointListSchema = z.array(checkpointSummarySchema);
export type CheckpointList = z.infer<typeof checkpointListSchema>;

export const restoreCheckpointResultSchema = z.object({
  restored: z.array(z.string().min(1)),
  repos: z.record(z.string(), repoKeySchema).default({}),
});
export type RestoreCheckpointResult = z.infer<typeof restoreCheckpointResultSchema>;

export const editErrorSchema = z.object({ error: z.string() });
export type EditError = z.infer<typeof editErrorSchema>;
