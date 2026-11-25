import { useCallback, useEffect, useState } from 'react';
import type { GeneralSettingsView, LlmProviderId, ThemeId } from '@fluid-coding/contracts';
import { settingsApi } from '../api/settings';
import { errorMessage } from '../lib/agentWorkbench';
import { applyTheme, DEFAULT_THEME_ID, resolveThemeId } from '../themes/applyTheme';
import { buildGeneralPatch, type CommandDrafts } from './model';

export interface GeneralSettingsController {
  view: GeneralSettingsView | null;
  drafts: CommandDrafts;
  selected: LlmProviderId | null;
  saving: boolean;
  saved: boolean;
  error: string | null;
  /** Optional for embedders that do not surface theme selection. */
  theme?: ThemeId;
  setTheme?(id: ThemeId): void;
  select(id: LlmProviderId): void;
  setCommand(id: LlmProviderId, command: string): void;
  save(): Promise<void>;
}

/** Loads machine-level settings and keeps edits local until the user presses Save. */
export function useGeneralSettings(): GeneralSettingsController {
  const [view, setView] = useState<GeneralSettingsView | null>(null);
  const [drafts, setDrafts] = useState<CommandDrafts>({});
  const [selected, setSelected] = useState<LlmProviderId | null>(null);
  const [theme, setThemeState] = useState<ThemeId>(DEFAULT_THEME_ID);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    settingsApi
      .general()
      .then((value) => {
        if (!active) return;
        setView(value);
        setSelected(value.selected);
        setThemeState(applyTheme(value.theme));
      })
      .catch((cause: unknown) => {
        if (active) setError(errorMessage(cause));
      });
    return () => {
      active = false;
    };
  }, []);

  const select = useCallback((id: LlmProviderId) => {
    setSelected(id);
    setSaved(false);
  }, []);

  /** A theme change stays a draft until Save; only the loaded/saved theme is applied. */
  const setTheme = useCallback((id: ThemeId) => {
    setThemeState(resolveThemeId(id));
    setSaved(false);
  }, []);

  const setCommand = useCallback((id: LlmProviderId, command: string) => {
    setDrafts((current) => ({ ...current, [id]: command }));
    setSaved(false);
  }, []);

  const save = useCallback(async () => {
    if (!view || saving) return;
    const patch = buildGeneralPatch(view, selected, drafts, theme);
    setSaving(true);
    try {
      const next = await settingsApi.patchGeneral(patch);
      setView(next);
      setSelected(next.selected);
      setThemeState(applyTheme(next.theme));
      setDrafts({});
      setSaved(true);
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }, [view, selected, drafts, theme, saving]);

  return { view, drafts, selected, theme, saving, saved, error, select, setTheme, setCommand, save };
}
