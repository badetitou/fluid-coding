import { z } from 'zod';
import { agentTrustModeSchema, pluginManifestSchema } from './agents';

// Mirrors fluid_core::setup and fluid_server::routes::setup (ADR-0015).
// The LLM is enrichment only: every LLM-derived field is validated here.

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

export const setupSourceSchema = z.enum(['deterministic', 'llm', 'mixed']);
export type SetupSource = z.infer<typeof setupSourceSchema>;

export const setupTaskProviderSchema = z.enum(['local', 'github', 'gitlab']);
export type SetupTaskProvider = z.infer<typeof setupTaskProviderSchema>;

export const setupRepoInputSchema = z.object({
  repoKey: nonBlank,
  path: nonBlank,
});
export type SetupRepoInput = z.infer<typeof setupRepoInputSchema>;

export const setupGuidedInputSchema = z.object({
  name: z.string().default(''),
  root: z.string().default(''),
  repos: z.array(setupRepoInputSchema).default([]),
  languages: z.array(z.string()).default([]),
  plugins: z.array(z.string()).default([]),
  trust: agentTrustModeSchema.default('propose'),
  taskProvider: setupTaskProviderSchema.default('local'),
});
export type SetupGuidedInput = z.infer<typeof setupGuidedInputSchema>;

export const setupRequestSchema = z.discriminatedUnion('mode', [
  z.object({
    mode: z.literal('chat'),
    text: nonBlank,
    guided: setupGuidedInputSchema.optional(),
  }),
  z.object({
    mode: z.literal('guided'),
    guided: setupGuidedInputSchema,
  }),
]);
export type SetupRequest = z.infer<typeof setupRequestSchema>;

export const setupProjectSummarySchema = z.object({
  id: nonBlank,
  name: nonBlank,
  root: nonBlank,
  active: z.boolean().default(false),
});
export type SetupProjectSummary = z.infer<typeof setupProjectSummarySchema>;

export const workspaceSourceSchema = z.enum(['env', 'currentDir', 'gitRoot', 'manifest']);
export type WorkspaceSource = z.infer<typeof workspaceSourceSchema>;

export const detectedWorkspaceSchema = z.object({
  root: nonBlank,
  name: z.string(),
  gitRoot: z.boolean(),
  configured: z.boolean(),
  source: workspaceSourceSchema,
  repoPaths: z.array(nonBlank).default([]),
});
export type DetectedWorkspace = z.infer<typeof detectedWorkspaceSchema>;

export const setupStatusSchema = z.object({
  needsSetup: z.boolean(),
  requiresProjectSelection: z.boolean().default(false),
  projects: z.array(setupProjectSummarySchema).default([]),
  availablePlugins: z.array(pluginManifestSchema).default([]),
  llmAvailable: z.boolean().default(false),
  detectedWorkspace: detectedWorkspaceSchema.nullable().default(null),
});
export type SetupStatus = z.infer<typeof setupStatusSchema>;

export const setupRepoProposalSchema = z.object({
  repoKey: nonBlank,
  path: nonBlank,
  languages: z.array(z.string()).default([]),
});
export type SetupRepoProposal = z.infer<typeof setupRepoProposalSchema>;

export const setupPluginChoiceSchema = z.object({
  id: nonBlank,
  enabled: z.boolean().default(false),
  reason: z.string().default(''),
});
export type SetupPluginChoice = z.infer<typeof setupPluginChoiceSchema>;

export const setupProposalSchema = z.object({
  source: setupSourceSchema,
  project: z.object({ name: nonBlank, root: nonBlank }),
  repos: z.array(setupRepoProposalSchema).min(1),
  plugins: z.array(setupPluginChoiceSchema).default([]),
  trust: agentTrustModeSchema.default('propose'),
  taskProvider: setupTaskProviderSchema.default('local'),
  questions: z.array(z.string()).default([]),
  warnings: z.array(z.string()).default([]),
});
export type SetupProposal = z.infer<typeof setupProposalSchema>;

export const setupApplyRequestSchema = z.object({
  proposal: setupProposalSchema,
  allowPermissions: z.array(z.string()).default([]),
});
export type SetupApplyRequest = z.infer<typeof setupApplyRequestSchema>;

export const setupApplyResultSchema = z.object({
  projectId: nonBlank,
  active: z.boolean().default(true),
  launchPath: z.string().default('/'),
});
export type SetupApplyResult = z.infer<typeof setupApplyResultSchema>;

export const setupErrorSchema = z.object({ error: z.string() });
export type SetupError = z.infer<typeof setupErrorSchema>;
