import { z } from 'zod';

// Mirrors fluid_core::plugins::{agent, narrative, edit, registry}. Rust structs own the wire
// shape; zod validates untrusted input at the CLI / HTTP boundary only.

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

export const agentTrustModeSchema = z.enum(['propose', 'edit', 'auto']);
export type AgentTrustMode = z.infer<typeof agentTrustModeSchema>;

export const pluginKindSchema = z.enum(['agent', 'language', 'narrative', 'editor']);
export type PluginKind = z.infer<typeof pluginKindSchema>;

export const pluginManifestSchema = z.object({
  id: nonBlank,
  label: nonBlank,
  kind: pluginKindSchema,
  version: nonBlank,
  capabilities: z.array(z.string()).default([]),
  config: z.record(z.string(), z.unknown()).nullable().optional(),
});
export type PluginManifest = z.infer<typeof pluginManifestSchema>;

export const patchHunkSchema = z.object({
  oldStart: z.number().int().min(1),
  oldLines: z.array(z.string()),
  newLines: z.array(z.string()),
});
export type PatchHunk = z.infer<typeof patchHunkSchema>;

export const filePatchSchema = z.object({
  path: nonBlank,
  hunks: z.array(patchHunkSchema),
  after: z.string().nullable().optional(),
});
export type FilePatch = z.infer<typeof filePatchSchema>;

export const patchProposalSchema = z.object({
  id: nonBlank,
  taskKey: nonBlank,
  files: z.array(filePatchSchema),
  summary: z.string(),
  baseCheckpoint: z.string().nullable().optional(),
});
export type PatchProposal = z.infer<typeof patchProposalSchema>;

export const agentRequestSchema = z.object({
  taskKey: nonBlank,
  prompt: z.string(),
  trust: agentTrustModeSchema.default('propose'),
  files: z.array(nonBlank).default([]),
  brief: z.record(z.string(), z.unknown()).nullable().optional(),
});
export type AgentRequest = z.infer<typeof agentRequestSchema>;

export const agentResponseSchema = z.object({
  agent: nonBlank,
  session: nonBlank,
  patches: z.array(patchProposalSchema).default([]),
  messages: z.array(z.string()).default([]),
  narrative: z.string().nullable().optional(),
});
export type AgentResponse = z.infer<typeof agentResponseSchema>;

/** CLI output is untrusted before the adapter maps it to an AgentResponse. */
export const agentCliOutputSchema = agentResponseSchema.extend({
  checkpoint: z.boolean().default(false),
});
export type AgentCliOutput = z.infer<typeof agentCliOutputSchema>;

export const narrativeRequestSchema = z.object({
  facts: z.record(z.string(), z.unknown()),
  tone: z.string().default(''),
  maxWords: z.number().int().nonnegative().default(0),
});
export type NarrativeRequest = z.infer<typeof narrativeRequestSchema>;

export const narrativeResponseSchema = z.object({
  text: z.string().min(1),
  provider: nonBlank,
  model: nonBlank,
  deterministic: z.boolean().default(false),
});
export type NarrativeResponse = z.infer<typeof narrativeResponseSchema>;

export const agentPluginsSchema = z.array(pluginManifestSchema);
export const narrativePluginsSchema = z.array(pluginManifestSchema);
