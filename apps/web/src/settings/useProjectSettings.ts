import { useCallback, useEffect, useState } from 'react';
import type { ProjectSettingsView, ProjectTrust } from '@fluid-coding/contracts';
import { projectsApi } from '../api/projects';
import { settingsApi } from '../api/settings';
import { errorMessage } from '../lib/agentWorkbench';
import {
  changeDraft,
  draftFromView,
  isDirty,
  patchFromView,
  type ProjectSettingsChange,
  type ProjectSettingsDraft,
} from './projectModel';

export interface ProjectSettingsController {
  view: ProjectSettingsView | null;
  draft: ProjectSettingsDraft | null;
  dirty: boolean;
  saving: boolean;
  saved: boolean;
  error: string | null;
  setDefaultTrust(value: ProjectTrust): void;
  setPlugins(value: string): void;
  setTaskProviders(value: string): void;
  /** Explicit save: writing the project manifest is riskier than General autosave. */
  save(): void;
}

/** Loads the active project and writes settings through PATCH /api/projects/{id}. */
export function useProjectSettings(): ProjectSettingsController {
  const [view, setView] = useState<ProjectSettingsView | null>(null);
  const [draft, setDraft] = useState<ProjectSettingsDraft | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    settingsApi
      .project()
      .then((value) => {
        if (!active) return;
        setView(value);
        setDraft(draftFromView(value));
      })
      .catch((cause: unknown) => {
        if (active) setError(errorMessage(cause));
      });
    return () => {
      active = false;
    };
  }, []);

  const apply = useCallback((change: ProjectSettingsChange) => {
    setDraft((current) => (current ? changeDraft(current, change) : current));
    setSaved(false);
    setError(null);
  }, []);

  const persist = useCallback(async () => {
    if (!view?.id || !draft || saving) return;
    setSaving(true);
    setSaved(false);
    setError(null);
    try {
      await projectsApi.update(view.id, patchFromView(view, draft));
      // The project route returns a Project; the settings view is the UI's single shape.
      const next = await settingsApi.project();
      setView(next);
      setDraft(draftFromView(next));
      setSaved(true);
    } catch (cause: unknown) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }, [view, draft, saving]);

  return {
    view,
    draft,
    dirty: view && draft ? isDirty(view, draft) : false,
    saving,
    saved,
    error,
    setDefaultTrust: (value) => apply({ kind: 'trust', value }),
    setPlugins: (value) => apply({ kind: 'plugins', value }),
    setTaskProviders: (value) => apply({ kind: 'taskProviders', value }),
    save: () => {
      void persist();
    },
  };
}
