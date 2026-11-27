import { useCallback, useEffect, useRef, useState } from 'react';
import type { ChangesViewMode, GeneralSettingsView } from '@fluid-coding/contracts';
import { settingsApi } from '../../api/settings';
import {
  announceExternalGeneralSettings,
  generalSettingsChangedEvent,
  generalSettingsExternalEvent,
} from '../../settings/events';

export interface ChangesViewModeController {
  mode: ChangesViewMode;
  error: string | null;
  setMode(mode: ChangesViewMode): void;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * The choice lives in machine-level General settings, never in the repository. This hook is only
 * imported by the lazy Changes page, so the settings seam stays out of the initial bundle.
 */
export function useChangesViewMode(): ChangesViewModeController {
  const [mode, setModeState] = useState<ChangesViewMode>('list');
  const [error, setError] = useState<string | null>(null);
  const confirmed = useRef<ChangesViewMode>('list');
  const generation = useRef(0);

  useEffect(() => {
    let active = true;
    void settingsApi.general().then(
      (view) => {
        confirmed.current = view.changesViewMode;
        if (active && generation.current === 0) setModeState(view.changesViewMode);
      },
      (cause: unknown) => { if (active) setError(errorMessage(cause)); },
    );
    const onSettings = (event: Event) => {
      const view = (event as CustomEvent<GeneralSettingsView>).detail;
      if (!view) return;
      confirmed.current = view.changesViewMode;
      if (generation.current === 0) setModeState(view.changesViewMode);
    };
    window.addEventListener(generalSettingsChangedEvent, onSettings);
    window.addEventListener(generalSettingsExternalEvent, onSettings);
    return () => {
      active = false;
      window.removeEventListener(generalSettingsChangedEvent, onSettings);
      window.removeEventListener(generalSettingsExternalEvent, onSettings);
    };
  }, []);

  const setMode = useCallback((next: ChangesViewMode) => {
    generation.current += 1;
    const request = generation.current;
    setModeState(next);
    void settingsApi.patchGeneral({ changesViewMode: next }).then(
      (view) => {
        if (request !== generation.current) return;
        confirmed.current = view.changesViewMode;
        setModeState(view.changesViewMode);
        setError(null);
        announceExternalGeneralSettings(view);
      },
      (cause: unknown) => {
        if (request !== generation.current) return;
        setModeState(confirmed.current);
        setError(errorMessage(cause));
      },
    );
  }, []);

  return { mode, error, setMode };
}
