import { useCallback, useEffect, useState } from 'react';
import type { GeneralSettingsPatch, GeneralSettingsView, LlmProviderId } from '@fluid-coding/contracts';
import { modelPatch } from '../settings/model';
import {
  announceExternalGeneralSettings,
  generalSettingsChangedEvent,
  generalSettingsExternalEvent,
} from '../settings/events';

export interface ChatSettingsController {
  settings: GeneralSettingsView | null;
  error: string | null;
  setProvider(id: LlmProviderId): void;
  setModel(model: string): void;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Provider/model selectors for both chat fields, backed by the same machine-level settings. */
export function useChatSettings(): ChatSettingsController {
  const [settings, setSettings] = useState<GeneralSettingsView | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    // Settings schemas stay out of the initial bundle until a chat field needs them.
    void import('../api/settings').then(({ settingsApi }) => settingsApi.general()).then(
      (view) => { if (active) setSettings(view); },
      (cause: unknown) => { if (active) setError(errorMessage(cause)); },
    );
    const onSettings = (event: Event) => {
      const view = (event as CustomEvent<GeneralSettingsView>).detail;
      if (view) setSettings(view);
    };
    window.addEventListener(generalSettingsChangedEvent, onSettings);
    window.addEventListener(generalSettingsExternalEvent, onSettings);
    return () => {
      active = false;
      window.removeEventListener(generalSettingsChangedEvent, onSettings);
      window.removeEventListener(generalSettingsExternalEvent, onSettings);
    };
  }, []);

  const changeSettings = useCallback(async (patch: GeneralSettingsPatch) => {
    try {
      const { settingsApi } = await import('../api/settings');
      const view = await settingsApi.patchGeneral(patch);
      setSettings(view);
      setError(null);
      announceExternalGeneralSettings(view);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, []);

  const setProvider = useCallback(
    (id: LlmProviderId) => { void changeSettings({ selected: id }); },
    [changeSettings],
  );

  const setModel = useCallback((model: string) => {
    const provider = settings?.providers.find((item) => item.id === settings.selected);
    if (!provider) return;
    const patch = modelPatch(provider, model);
    if (Object.keys(patch).length) void changeSettings(patch);
  }, [settings, changeSettings]);

  return { settings, error, setProvider, setModel };
}
