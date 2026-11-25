import type {
  GeneralSettingsPatch,
  GeneralSettingsView,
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

/** Builds the smallest patch that expresses the user's explicit edits. */
export function buildGeneralPatch(
  view: GeneralSettingsView,
  selected: LlmProviderId | null,
  drafts: CommandDrafts,
  theme?: ThemeId,
  railPosition?: RailPosition,
): GeneralSettingsPatch {
  const patch: GeneralSettingsPatch = {};
  if (selected !== view.selected) patch.selected = selected;
  if (theme !== undefined && theme !== view.theme) patch.theme = theme;
  if (railPosition !== undefined && railPosition !== view.railPosition) {
    patch.railPosition = railPosition;
  }
  const commands: NonNullable<GeneralSettingsPatch['commands']> = {};
  for (const provider of view.providers) {
    const draft = drafts[provider.id];
    if (draft !== undefined && draft.trim() !== provider.command) {
      commands[provider.id] = draft.trim();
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
    effectiveCommand: chosen?.command ?? 'claude -p',
  };
}
