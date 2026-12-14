import { useCallback, useEffect, useRef, useState } from 'react';
import type {
  ChangesViewMode,
  ForgeKind,
  GeneralSettingsPatch,
  GeneralSettingsView,
  LlmProviderId,
  RailPosition,
  ThemeId,
} from '@fluid-coding/contracts';
import { settingsApi } from '../api/settings';
import { errorMessage } from '../lib/agentWorkbench';
import { applyTheme } from '../themes/applyTheme';
import {
  changeGeneralSettings,
  initialGeneralState,
  type GeneralSettingsChange,
  type GeneralSettingsState,
} from './autosave';
import {
  announceGeneralSettings,
  announceRailPosition,
  generalSettingsExternalEvent,
} from './events';
import { forgePluginPatch } from './forgeChoices';
import type { TracingDraft } from './model';
import { controllerFields, type GeneralSettingsController } from './controllerFields';

const AUTOSAVE_DELAY_MS = 250;

export type { GeneralSettingsController } from './controllerFields';

/** Loads machine-level settings and applies every edit immediately, persisting it shortly after. */
export function useGeneralSettings(): GeneralSettingsController {
  const [state, setState] = useState<GeneralSettingsState | null>(null);
  const current = useRef<GeneralSettingsState | null>(null);
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const accept = useCallback((next: GeneralSettingsState) => {
    current.current = next;
    setState(next);
  }, []);

  const persist = useCallback(
    (patch: GeneralSettingsPatch) => {
      if (Object.keys(patch).length === 0) return;
      setSaving(true);
      // Writes are serialized so rapid edits cannot overwrite each other on disk.
      queue.current = queue.current
        .then(() => settingsApi.patchGeneral(patch))
        .then((next) => {
          const state = current.current;
          if (state) accept({ ...state, view: next });
          setSaved(true);
          setError(null);
        })
        .catch((cause: unknown) => {
          setSaved(false);
          setError(errorMessage(cause));
        })
        .finally(() => setSaving(false));
    },
    [accept],
  );

  const applyChange = useCallback(
    (change: GeneralSettingsChange) => {
      const state = current.current;
      if (!state) return;
      const transition = changeGeneralSettings(state, change);
      accept(transition.state);
      applyTheme(transition.view.theme);
      announceRailPosition(transition.view.railPosition);
      announceGeneralSettings(transition.view);
      setSaved(false);
      setError(null);
      if (timer.current) clearTimeout(timer.current);
      // Text fields change on every keystroke; coalesce them before writing.
      timer.current = setTimeout(() => {
        timer.current = null;
        persist(transition.patch);
      }, AUTOSAVE_DELAY_MS);
    },
    [accept, persist],
  );

  useEffect(() => {
    let active = true;
    settingsApi
      .general()
      .then((value) => {
        if (!active) return;
        const loaded = initialGeneralState(value);
        accept(loaded);
        applyTheme(loaded.theme);
        announceRailPosition(loaded.railPosition);
      })
      .catch((cause: unknown) => {
        if (active) setError(errorMessage(cause));
      });
    return () => {
      active = false;
      if (timer.current) clearTimeout(timer.current);
    };
  }, [accept]);

  useEffect(() => {
    const onExternal = (event: Event) => {
      const view = (event as CustomEvent<GeneralSettingsView>).detail;
      if (!view) return;
      // A dock selection is already saved; the pending local draft would overwrite it.
      if (timer.current) clearTimeout(timer.current);
      timer.current = null;
      accept(initialGeneralState(view));
      applyTheme(view.theme);
      announceRailPosition(view.railPosition);
    };
    window.addEventListener(generalSettingsExternalEvent, onExternal);
    return () => window.removeEventListener(generalSettingsExternalEvent, onExternal);
  }, [accept]);

  const select = useCallback(
    (id: string) => applyChange({ kind: 'select', id }),
    [applyChange],
  );
  const setTheme = useCallback((id: ThemeId) => applyChange({ kind: 'theme', id }), [applyChange]);
  const setRailPosition = useCallback(
    (position: RailPosition) => applyChange({ kind: 'rail', position }),
    [applyChange],
  );
  const setTracing = useCallback(
    (patch: Partial<TracingDraft>) => applyChange({ kind: 'tracing', patch }),
    [applyChange],
  );
  const setConfirmBranchDelete = useCallback(
    (enabled: boolean) => applyChange({ kind: 'confirmBranchDelete', enabled }),
    [applyChange],
  );
  const setCleanupClosedIssueBranches = useCallback(
    (enabled: boolean) => applyChange({ kind: 'cleanupClosedIssueBranches', enabled }),
    [applyChange],
  );
  const setChangesViewMode = useCallback(
    (mode: ChangesViewMode) => applyChange({ kind: 'changesViewMode', mode }),
    [applyChange],
  );
  // Saved at once, not optimistically: the server refuses a plugin that does not serve the provider
  // and the picker keeps showing what is really in effect.
  const setForgePlugin = useCallback(
    (provider: ForgeKind, id: string) => persist(forgePluginPatch(provider, id)),
    [persist],
  );
  const setCommand = useCallback(
    (id: LlmProviderId, command: string) => applyChange({ kind: 'command', id, command }),
    [applyChange],
  );

  return {
    ...controllerFields(state),
    saving,
    saved,
    error,
    select,
    setTheme,
    setRailPosition,
    setTracing,
    setConfirmBranchDelete,
    setCleanupClosedIssueBranches,
    setChangesViewMode,
    setForgePlugin,
    setCommand,
  };
}
