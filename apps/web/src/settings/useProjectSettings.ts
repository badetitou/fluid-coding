import { useEffect, useState } from 'react';
import type { ProjectSettingsView } from '@fluid-coding/contracts';
import { settingsApi } from '../api/settings';
import { errorMessage } from '../lib/agentWorkbench';

export interface ProjectSettingsController {
  view: ProjectSettingsView | null;
  error: string | null;
}

/** Read-only project view: changes are made under /setup, not from these panels. */
export function useProjectSettings(): ProjectSettingsController {
  const [view, setView] = useState<ProjectSettingsView | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    settingsApi
      .project()
      .then((value) => {
        if (active) setView(value);
      })
      .catch((cause: unknown) => {
        if (active) setError(errorMessage(cause));
      });
    return () => {
      active = false;
    };
  }, []);

  return { view, error };
}
