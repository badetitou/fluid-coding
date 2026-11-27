import type {
  GeneralSettingsPatch,
  GeneralSettingsView,
  LlmProvider,
  LlmProviderId,
  RailPosition,
  ThemeId,
} from '@fluid-coding/contracts';

export type SettingsTab = 'general' | 'project' | 'agents';

export const settingsTabs: readonly SettingsTab[] = ['general', 'project', 'agents'];

/** Roving tabindex navigation for the settings tabs; returns null for unhandled keys. */
export function nextSettingsTab(
  current: SettingsTab,
  key: string,
): SettingsTab | null {
  if (key === 'Home') return 'general';
  if (key === 'End') return 'agents';
  const index = settingsTabs.indexOf(current);
  const step = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
  if (!step) return null;
  return settingsTabs[(index + step + settingsTabs.length) % settingsTabs.length] ?? current;
}

export type CommandDrafts = Partial<Record<LlmProviderId, string>>;

/** Draft of the local trace settings; both values are always present in the controller. */
export interface TracingDraft {
  sessionTracing: boolean;
  captureGenAiContent: boolean;
}

/** The model named in a command, or the first discovered one before a choice is saved. */
export function providerModel(provider: LlmProvider, command: string): string | null {
  if (provider.models.length === 0) return null;
  const tokens = command.trim().split(/\s+/);
  return provider.models.find((model) => tokens.includes(model)) ?? provider.models[0] ?? null;
}

/** Rebuilds the command for a discovered model using the provider's own template. */
export function commandWithModel(provider: LlmProvider, model: string): string {
  return provider.modelCommand?.replace('{model}', model) ?? provider.command;
}

/** Patch for a model chosen in the dock; unknown models produce no write. */
export function modelPatch(provider: LlmProvider, model: string): GeneralSettingsPatch {
  if (!provider.models.includes(model)) return {};
  return { commands: { [provider.id]: commandWithModel(provider, model) } };
}

/** Builds the smallest patch that expresses the user's explicit edits. */
export function buildGeneralPatch(
  view: GeneralSettingsView,
  selected: LlmProviderId | null,
  drafts: CommandDrafts,
  theme?: ThemeId,
  railPosition?: RailPosition,
  tracing?: TracingDraft,
  confirmBranchDelete?: boolean,
): GeneralSettingsPatch {
  const patch: GeneralSettingsPatch = {};
  if (selected !== view.selected) patch.selected = selected;
  if (theme !== undefined && theme !== view.theme) patch.theme = theme;
  if (railPosition !== undefined && railPosition !== view.railPosition) {
    patch.railPosition = railPosition;
  }
  if (tracing?.sessionTracing !== undefined && tracing.sessionTracing !== view.sessionTracing) {
    patch.sessionTracing = tracing.sessionTracing;
  }
  if (
    tracing?.captureGenAiContent !== undefined &&
    tracing.captureGenAiContent !== view.captureGenAiContent
  ) {
    patch.captureGenAiContent = tracing.captureGenAiContent;
  }
  if (confirmBranchDelete !== undefined && confirmBranchDelete !== view.confirmBranchDelete) {
    patch.confirmBranchDelete = confirmBranchDelete;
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

/** Applies a patch to a view without touching I/O; used by the mock seam and after save. */
export function applyPatchToView(
  view: GeneralSettingsView,
  patch: GeneralSettingsPatch,
): GeneralSettingsView {
  const selected = patch.selected === undefined ? view.selected : patch.selected;
  const providers = view.providers.map((provider) => {
    const command = patch.commands?.[provider.id] ?? provider.command;
    return {
      ...provider,
      command,
      source: patch.commands?.[provider.id] === undefined ? provider.source : ('override' as const),
    };
  });
  const chosen = providers.find((provider) => provider.id === selected);
  return {
    ...view,
    selected,
    providers,
    theme: patch.theme ?? view.theme,
    railPosition: patch.railPosition ?? view.railPosition,
    sessionTracing: patch.sessionTracing ?? view.sessionTracing,
    captureGenAiContent: patch.captureGenAiContent ?? view.captureGenAiContent,
    confirmBranchDelete: patch.confirmBranchDelete ?? view.confirmBranchDelete,
    effectiveCommand: chosen?.command ?? 'claude -p',
  };
}
