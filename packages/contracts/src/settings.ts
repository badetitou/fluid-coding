import { z } from 'zod';
import { forgeKindSchema } from './forge';
import { projectTrustSchema } from './project';
import { themeIdSchema } from './theme';

// General settings are machine-level LLM configuration; project settings describe the local repo.

export const llmProviderIdSchema = z.enum(['opencode', 'codex', 'claude', 'copilot', 'dsh']);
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
  // Models discovered on the machine; empty when the provider has no model discovery.
  models: z.array(z.string()).default([]),
  // True when `models` are installed on this machine; false for the backend's known aliases.
  modelsInstalled: z.boolean().default(true),
  // The chat can pick a model; the ACP adapter applies it, so it is never part of `command`.
  takesModel: z.boolean().default(false),
  // How to install the ACP adapter when the provider needs one (ADR-0054).
  installHint: z.string().nullable().default(null),
  // The model chosen in the chat for this provider; null keeps the provider's own default.
  model: z.string().nullable().default(null),
});
export type LlmProvider = z.infer<typeof llmProviderSchema>;

export const railPositionSchema = z.enum(['left', 'right']);
export type RailPosition = z.infer<typeof railPositionSchema>;

/** Changes view grouping: the flat list, or the tree shaped by `fluid-core`. */
export const changesViewModeSchema = z.enum(['list', 'tree']);
export type ChangesViewMode = z.infer<typeof changesViewModeSchema>;

/** An agent the plugin registry can run (ADR-0064), offered by the default-agent picker. */
export const agentChoiceSchema = z.object({
  id: z.string(),
  label: z.string(),
  // The provider whose command and model a built-in ACP agent uses; null for an installed agent.
  provider: llmProviderIdSchema.nullable().default(null),
});
export type AgentChoice = z.infer<typeof agentChoiceSchema>;

/** A bound Forge plugin that serves a provider's accounts. */
export const forgePluginChoiceSchema = z.object({ id: z.string(), label: z.string() });
export type ForgePluginChoice = z.infer<typeof forgePluginChoiceSchema>;

/** The forge plugin choice for one provider (ADR-0064): the built-in unless another is chosen. */
export const forgeProviderViewSchema = z.object({
  provider: forgeKindSchema,
  // The plugin that serves the provider's accounts: the saved choice, else the built-in.
  selected: z.string(),
  // Bound Forge plugins that declare this provider, the built-in first.
  plugins: z.array(forgePluginChoiceSchema),
  // Why `selected` cannot serve accounts now (uninstalled, unbound); null when it can.
  error: z.string().nullable().default(null),
});
export type ForgeProviderView = z.infer<typeof forgeProviderViewSchema>;

export const captureLevelSchema = z.enum(['tool-args', 'messages', 'results']);
export type CaptureLevel = z.infer<typeof captureLevelSchema>;

export const generalSettingsViewSchema = z.object({
  version: z.literal(1),
  providers: z.array(llmProviderSchema),
  // Bound agents of the registry; the picker lists these.
  agents: z.array(agentChoiceSchema).default([]),
  // The agent that runs when none is named; null until the user picks one.
  defaultAgent: z.string().nullable().default(null),
  // The provider behind the default agent when it is a built-in ACP agent; derived by the server.
  selected: llmProviderIdSchema.nullable(),
  effectiveCommand: z.string(),
  // Older servers omit it; the machine-level default matches the server model.
  theme: themeIdSchema.default('fluid-dark'),
  // Older servers omit it; preserve the historical left-hand rail.
  railPosition: railPositionSchema.default('left'),
  // Local session traces are on by default; capturing payloads stays opt-in.
  sessionTracing: z.boolean().default(true),
  // Opt-in content levels kept in local traces (ADR-0085); empty records no content.
  captureContent: z.array(captureLevelSchema).default([]),
  // Asks before the branch selector deletes a branch and its worktree; on unless the user opts out.
  confirmBranchDelete: z.boolean().default(true),
  // Removes an issue's worktree and merged branch when its forge issue closes; on by default (#391).
  cleanupClosedIssueBranches: z.boolean().default(true),
  // Older servers omit it; the Changes view keeps its historical flat list.
  changesViewMode: changesViewModeSchema.default('list'),
  // Older servers omit it; no entry means the built-in plugins serve every provider.
  forgePlugins: z.array(forgeProviderViewSchema).default([]),
});
export type GeneralSettingsView = z.infer<typeof generalSettingsViewSchema>;

export const generalSettingsPatchSchema = z.object({
  // An agent id from the registry; null clears the default.
  defaultAgent: z.string().nullable().optional(),
  commands: z.partialRecord(llmProviderIdSchema, z.string()).optional(),
  // Drops these providers' command overrides, so their ACP default applies again.
  clearCommands: z.array(llmProviderIdSchema).optional(),
  // Chosen model per provider; null clears the choice back to the provider's default.
  modelChoices: z.partialRecord(llmProviderIdSchema, z.string().nullable()).optional(),
  theme: themeIdSchema.optional(),
  railPosition: railPositionSchema.optional(),
  sessionTracing: z.boolean().optional(),
  captureContent: z.array(captureLevelSchema).optional(),
  confirmBranchDelete: z.boolean().optional(),
  cleanupClosedIssueBranches: z.boolean().optional(),
  changesViewMode: changesViewModeSchema.optional(),
  // Forge plugin per provider; null returns the provider to its built-in plugin.
  forgePlugins: z.partialRecord(forgeKindSchema, z.string().nullable()).optional(),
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
  defaultTrust: projectTrustSchema,
  plugins: z.array(z.string()).default([]),
  // A PATCH replaces the whole settings object; the view must expose tags so they survive the round trip.
  tags: z.array(z.string()).default([]),
  taskProviders: z.array(z.string()).default([]),
  dataSource: z.enum(['real', 'demo']),
  warnings: z.array(z.string()).default([]),
});
export type ProjectSettingsView = z.infer<typeof projectSettingsViewSchema>;
