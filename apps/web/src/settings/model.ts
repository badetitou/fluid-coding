import type {
  CaptureLevel,
  ChangesViewMode,
  GeneralSettingsPatch,
  GeneralSettingsView,
  LlmProvider,
  LlmProviderId,
  RailPosition,
  ThemeId,
} from '@fluid-coding/contracts';
import { applyForgePatch } from './forgeChoices';

export type SettingsTab = 'general' | 'project' | 'agents';

export const settingsTabs: readonly SettingsTab[] = ['general', 'project', 'agents'];

/** The rail has two entries: Agents is folded into General as "Agents and providers". */
export type SettingsRailTab = 'general' | 'project';

export const settingsRail: readonly SettingsRailTab[] = ['general', 'project'];

export function railTab(tab: SettingsTab): SettingsRailTab {
  return tab === 'project' ? 'project' : 'general';
}

export type CommandDrafts = Partial<Record<LlmProviderId, string>>;

/** Draft of the local trace settings; both values are always present in the controller. */
export interface TracingDraft {
  sessionTracing: boolean;
  captureContent: CaptureLevel[];
}

/** Every capture level, in the order the settings page lists them. */
export const CAPTURE_LEVELS: readonly CaptureLevel[] = ['messages', 'tool-args', 'results'];

/** Whether two level lists hold the same levels, whatever their order. */
export function sameLevels(a: readonly CaptureLevel[], b: readonly CaptureLevel[]): boolean {
  return a.length === b.length && a.every((level) => b.includes(level));
}

/** The levels with `level` switched on or off; each level appears once, in a stable order. */
export function toggleLevel(
  levels: readonly CaptureLevel[],
  level: CaptureLevel,
  enabled: boolean,
): CaptureLevel[] {
  const next = new Set(levels);
  if (enabled) next.add(level);
  else next.delete(level);
  return CAPTURE_LEVELS.filter((candidate) => next.has(candidate));
}

/** The selector option that keeps the provider's own command: no model is named. */
export const DEFAULT_MODEL = '';

/** The model chosen for a provider, or null for the provider's default. Never part of the command. */
export function providerModel(provider: LlmProvider): string | null {
  return provider.model && provider.models.includes(provider.model) ? provider.model : null;
}

/** The model the selected provider runs with, to send with a chat request; undefined for default. */
export function selectedModel(settings: GeneralSettingsView | null): string | undefined {
  const provider = settings?.providers.find((item) => item.id === settings.selected);
  if (!provider) return undefined;
  return providerModel(provider) ?? undefined;
}

/**
 * Patch for a model chosen in the chat selector. The adapter applies the model over ACP, so it is
 * stored beside the command. "default" clears the choice; unknown models produce no write.
 */
export function modelPatch(provider: LlmProvider, model: string): GeneralSettingsPatch {
  if (model === DEFAULT_MODEL) {
    return provider.takesModel ? { modelChoices: { [provider.id]: null } } : {};
  }
  if (!provider.models.includes(model)) return {};
  return { modelChoices: { [provider.id]: model } };
}

/** Builds the smallest patch that expresses the user's explicit edits. */
export function buildGeneralPatch(
  view: GeneralSettingsView,
  defaultAgent: string | null,
  drafts: CommandDrafts,
  theme?: ThemeId,
  railPosition?: RailPosition,
  tracing?: TracingDraft,
  confirmBranchDelete?: boolean,
  changesViewMode?: ChangesViewMode,
  cleanupClosedIssueBranches?: boolean,
): GeneralSettingsPatch {
  const patch: GeneralSettingsPatch = {};
  if (defaultAgent !== view.defaultAgent) patch.defaultAgent = defaultAgent;
  if (theme !== undefined && theme !== view.theme) patch.theme = theme;
  if (railPosition !== undefined && railPosition !== view.railPosition) {
    patch.railPosition = railPosition;
  }
  if (tracing?.sessionTracing !== undefined && tracing.sessionTracing !== view.sessionTracing) {
    patch.sessionTracing = tracing.sessionTracing;
  }
  if (tracing?.captureContent !== undefined && !sameLevels(tracing.captureContent, view.captureContent)) {
    patch.captureContent = tracing.captureContent;
  }
  if (confirmBranchDelete !== undefined && confirmBranchDelete !== view.confirmBranchDelete) {
    patch.confirmBranchDelete = confirmBranchDelete;
  }
  if (changesViewMode !== undefined && changesViewMode !== view.changesViewMode) {
    patch.changesViewMode = changesViewMode;
  }
  if (
    cleanupClosedIssueBranches !== undefined &&
    cleanupClosedIssueBranches !== view.cleanupClosedIssueBranches
  ) {
    patch.cleanupClosedIssueBranches = cleanupClosedIssueBranches;
  }
  const commands: NonNullable<GeneralSettingsPatch['commands']> = {};
  for (const provider of view.providers) {
    const draft = drafts[provider.id]?.trim();
    // An empty edit is a transient typing state, not a command to store.
    if (draft && draft !== provider.command) {
      commands[provider.id] = draft;
    }
  }
  if (Object.keys(commands).length) patch.commands = commands;
  return patch;
}

/**
 * Applies a patch to a view without touching I/O; used by the mock seam and after save.
 * `defaults` gives the command a cleared provider returns to (the server proposes it).
 */
export function applyPatchToView(
  view: GeneralSettingsView,
  patch: GeneralSettingsPatch,
  defaults: Partial<Record<LlmProviderId, string>> = {},
): GeneralSettingsView {
  const defaultAgent = patch.defaultAgent === undefined ? view.defaultAgent : patch.defaultAgent;
  // The server derives the provider behind the default agent; the mock seam does the same.
  const selected = view.agents.find((agent) => agent.id === defaultAgent)?.provider ?? null;
  const cleared = new Set(patch.clearCommands ?? []);
  const providers = view.providers.map((provider) => {
    if (cleared.has(provider.id)) {
      return { ...provider, command: defaults[provider.id] ?? provider.command, source: 'default' as const };
    }
    const command = patch.commands?.[provider.id] ?? provider.command;
    const choice = patch.modelChoices?.[provider.id];
    return {
      ...provider,
      command,
      model: choice === undefined ? provider.model : choice,
      source: patch.commands?.[provider.id] === undefined ? provider.source : ('override' as const),
    };
  });
  const chosen = providers.find((provider) => provider.id === selected);
  return {
    ...view,
    defaultAgent,
    selected,
    providers,
    theme: patch.theme ?? view.theme,
    railPosition: patch.railPosition ?? view.railPosition,
    sessionTracing: patch.sessionTracing ?? view.sessionTracing,
    captureContent: patch.captureContent ?? view.captureContent,
    confirmBranchDelete: patch.confirmBranchDelete ?? view.confirmBranchDelete,
    changesViewMode: patch.changesViewMode ?? view.changesViewMode,
    cleanupClosedIssueBranches: patch.cleanupClosedIssueBranches ?? view.cleanupClosedIssueBranches,
    forgePlugins: applyForgePatch(view.forgePlugins, patch),
    effectiveCommand: chosen?.command ?? 'claude-agent-acp',
  };
}
