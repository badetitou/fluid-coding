import { z } from 'zod';
import { themeIdSchema } from './theme';

// General settings are machine-level LLM configuration; project settings describe the local repo.

export const llmProviderIdSchema = z.enum(['opencode', 'codex', 'claude', 'copilot']);
export type LlmProviderId = z.infer<typeof llmProviderIdSchema>;

export const llmDetectionSourceSchema = z.enum(['override', 'default']);
export type LlmDetectionSource = z.infer<typeof llmDetectionSourceSchema>;

export const llmProviderSchema = z.object({
  id: llmProviderIdSchema,
  label: z.string(),
  command: z.string(),
  detected: z.boolean(),
  path: z.string().nullable(),
  source: llmDetectionSourceSchema,
});
export type LlmProvider = z.infer<typeof llmProviderSchema>;

export const railPositionSchema = z.enum(['left', 'right']);
export type RailPosition = z.infer<typeof railPositionSchema>;

export const generalSettingsViewSchema = z.object({
  version: z.literal(1),
  providers: z.array(llmProviderSchema),
  selected: llmProviderIdSchema.nullable(),
  effectiveCommand: z.string(),
  // Older servers omit it; the machine-level default matches the server model.
  theme: themeIdSchema.default('fluid-dark'),
  // Older servers omit it; preserve the historical left-hand rail.
  railPosition: railPositionSchema.default('left'),
});
export type GeneralSettingsView = z.infer<typeof generalSettingsViewSchema>;

export const generalSettingsPatchSchema = z.object({
  selected: llmProviderIdSchema.nullable().optional(),
  commands: z.partialRecord(llmProviderIdSchema, z.string()).optional(),
  theme: themeIdSchema.optional(),
  railPosition: railPositionSchema.optional(),
});
export type GeneralSettingsPatch = z.infer<typeof generalSettingsPatchSchema>;

export const projectSettingsRepoSchema = z.object({
  key: z.string(),
  path: z.string(),
  languages: z.array(z.string()).default([]),
});
export type ProjectSettingsRepo = z.infer<typeof projectSettingsRepoSchema>;

export const projectSettingsViewSchema = z.object({
  configured: z.boolean(),
  id: z.string().nullable(),
  name: z.string(),
  root: z.string(),
  repos: z.array(projectSettingsRepoSchema).default([]),
  defaultTrust: z.enum(['propose', 'edit', 'auto']),
  plugins: z.array(z.string()).default([]),
  taskProviders: z.array(z.string()).default([]),
  dataSource: z.enum(['real', 'demo']),
  warnings: z.array(z.string()).default([]),
});
export type ProjectSettingsView = z.infer<typeof projectSettingsViewSchema>;
