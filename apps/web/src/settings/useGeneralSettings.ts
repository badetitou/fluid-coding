import { useCallback, useEffect, useRef, useState } from 'react';
import type {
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
  pendingView,
  type GeneralSettingsChange,
  type GeneralSettingsState,
} from './autosave';
import { announceGeneralSettings, announceRailPosition } from './events';
import type { CommandDrafts, TracingDraft } from './model';

const AUTOSAVE_DELAY_MS = 250;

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
  railPosition?: RailPosition;
  setRailPosition?(position: RailPosition): void;
  /** Optional for embedders that do not surface trace settings. */
  tracing?: TracingDraft;
  setTracing?(patch: Partial<TracingDraft>): void;
  select(id: LlmProviderId): void;
  setCommand(id: LlmProviderId, command: string): void;
}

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

  const select = useCallback(
    (id: LlmProviderId) => applyChange({ kind: 'select', id }),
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
  const setCommand = useCallback(
    (id: LlmProviderId, command: string) => applyChange({ kind: 'command', id, command }),
    [applyChange],
  );

  return {
    view: state ? pendingView(state) : null,
    drafts: state?.drafts ?? {},
    selected: state?.selected ?? null,
    theme: state?.theme,
    railPosition: state?.railPosition,
    tracing: state?.tracing,
    saving,
    saved,
    error,
    select,
    setTheme,
    setRailPosition,
    setTracing,
    setCommand,
  };
}
