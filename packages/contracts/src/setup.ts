import { z } from 'zod';
import { agentTrustModeSchema, pluginManifestSchema } from './agents';
import {
  projectKindSchema,
  projectPharoConfigSchema,
  repoPathSchema,
  remoteRepoUrlSchema,
  type ProjectKind,
} from './project';

// Mirrors fluid_core::setup and fluid_server::routes::setup (ADR-0015).
// The LLM is enrichment only: every LLM-derived field is validated here.

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');

export const setupSourceSchema = z.enum(['deterministic', 'llm', 'mixed']);
export type SetupSource = z.infer<typeof setupSourceSchema>;

export const setupTaskProviderSchema = z.enum(['local', 'github', 'gitlab']);
export type SetupTaskProvider = z.infer<typeof setupTaskProviderSchema>;

/** Sensitive capabilities a proposal surfaces for explicit consent (ADR-0015). */
export const setupPermissionSchema = z.enum([
  'workspace:write',
  'network:out',
  'process:spawn',
]);
export type SetupPermission = z.infer<typeof setupPermissionSchema>;

export const setupRepoInputSchema = z.object({
  repoKey: nonBlank,
  path: repoPathSchema.nullish(),
  remoteUrl: remoteRepoUrlSchema.nullish(),
});
export type SetupRepoInput = z.infer<typeof setupRepoInputSchema>;

export const setupGuidedInputSchema = z.object({
  name: z.string().default(''),
  root: z.string().default(''),
  kind: projectKindSchema,
  pharoConfig: projectPharoConfigSchema.nullish(),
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
  path: repoPathSchema.nullish(),
  remoteUrl: remoteRepoUrlSchema.nullish(),
  languages: z.array(z.string()).default([]),
});
export type SetupRepoProposal = z.infer<typeof setupRepoProposalSchema>;

export const setupPluginChoiceSchema = z.object({
  id: nonBlank,
  enabled: z.boolean().default(false),
  reason: z.string().default(''),
});
export type SetupPluginChoice = z.infer<typeof setupPluginChoiceSchema>;

const checkSetupRepos = (value: {
  repos: Array<{ path?: string | null; remoteUrl?: string | null }>;
  kind?: ProjectKind | null;
}): boolean => {
  const pharo = value.kind === 'pharo';
  const paths = value.repos.flatMap((repo) => (repo.path == null ? [] : [repo.path]));
  return (
    new Set(paths).size === paths.length &&
    value.repos.every((repo) => (pharo ? repo.remoteUrl != null : repo.path != null))
  );
};

export const setupProposalSchema = z
  .object({
    source: setupSourceSchema,
    project: z.object({ name: nonBlank, root: nonBlank }),
    kind: projectKindSchema,
    pharoConfig: projectPharoConfigSchema.nullish(),
    repos: z.array(setupRepoProposalSchema).min(1),
    plugins: z.array(setupPluginChoiceSchema).default([]),
    permissions: z.array(setupPermissionSchema).default([]),
    trust: agentTrustModeSchema.default('propose'),
    taskProvider: setupTaskProviderSchema.default('local'),
    questions: z.array(z.string()).default([]),
    warnings: z.array(z.string()).default([]),
  })
  .refine(
    checkSetupRepos,
    'local repos need a path and pharo repos need a remote URL; repo paths must be unique',
  );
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
