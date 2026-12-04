import type { ForgeKind, ForgeProviderView, GeneralSettingsPatch } from '@fluid-coding/contracts';

export interface ForgeOption {
  id: string;
  label: string;
}

/** The registry id of a provider's built-in plugin, the default choice. */
export function builtinForgePlugin(provider: ForgeKind): string {
  return `forge:${provider}`;
}

/**
 * The providers that need a picker: more than one bound plugin serves them, or the saved choice
 * cannot serve now (so the user can still go back to a working plugin).
 */
export function forgePickerRows(choices: readonly ForgeProviderView[]): ForgeProviderView[] {
  return choices.filter((choice) => choice.plugins.length > 1 || choice.error !== null);
}

/**
 * The options of one provider's picker: the plugins that serve it, preceded by the saved choice
 * when the registry no longer lists it, so the select never shows a plugin that will not run.
 */
export function forgeOptions(choice: ForgeProviderView): ForgeOption[] {
  const listed = choice.plugins.map(({ id, label }) => ({ id, label }));
  if (listed.some((option) => option.id === choice.selected)) return listed;
  return [{ id: choice.selected, label: `${choice.selected} (not available)` }, ...listed];
}

/** The patch for picking `id`; the built-in is the default, so it clears the choice. */
export function forgePluginPatch(provider: ForgeKind, id: string): GeneralSettingsPatch {
  return { forgePlugins: { [provider]: id === builtinForgePlugin(provider) ? null : id } };
}

/** The view after a patch, for the mock seam: the server answers with the real one. */
export function applyForgePatch(
  choices: readonly ForgeProviderView[],
  patch: GeneralSettingsPatch,
): ForgeProviderView[] {
  return choices.map((choice) => {
    const next = patch.forgePlugins?.[choice.provider];
    if (next === undefined) return choice;
    const selected = next ?? builtinForgePlugin(choice.provider);
    const serves = choice.plugins.some((plugin) => plugin.id === selected);
    return { ...choice, selected, error: serves ? null : choice.error };
  });
}
