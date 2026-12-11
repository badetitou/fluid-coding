import { useCallback, useEffect, useState } from 'react';
import type { PerPluginSettings } from '@fluid-coding/contracts';
import { pluginSettings, savePluginSettings } from '../api/marketplace';
import { errorMessage } from '../lib/agentWorkbench';

/** Structure's project choice to draw every node, shared by the graph toolbar and the Plugins page. */
export interface ShowAllNodes {
  /** The persisted choice; `false` until the settings answer, and when they cannot be read. */
  showAll: boolean;
  /** The settings answer arrived or failed, so the graph may be requested. */
  loaded: boolean;
  /** The settings can be changed: they loaded and no save is running. */
  ready: boolean;
  saving: boolean;
  error: string | null;
  /** Persists the choice first; callers refresh what depends on it once this resolves. */
  setShowAll: (next: boolean) => void;
}

/** Returns the settings with only Structure's flag changed; the other plugins' options stay as they are. */
export function withShowAllNodes(settings: PerPluginSettings, showAllNodes: boolean): PerPluginSettings {
  return { ...settings, structure: { ...settings.structure, showAllNodes } };
}

/** Loads the project's plugin settings and saves the Show all nodes choice, one save at a time. */
export function useShowAllNodes(): ShowAllNodes {
  const [settings, setSettings] = useState<PerPluginSettings | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    pluginSettings()
      .then((next) => {
        if (live) setSettings(next);
      })
      .catch((cause: unknown) => {
        if (live) setError(errorMessage(cause));
      })
      .finally(() => {
        if (live) setLoaded(true);
      });
    return () => {
      live = false;
    };
  }, []);

  const setShowAll = useCallback(
    (next: boolean) => {
      if (!settings || saving) return;
      setSaving(true);
      setError(null);
      savePluginSettings(withShowAllNodes(settings, next))
        .then((saved) => setSettings(saved))
        .catch((cause: unknown) => setError(errorMessage(cause)))
        .finally(() => setSaving(false));
    },
    [settings, saving],
  );

  return {
    showAll: settings?.structure.showAllNodes ?? false,
    loaded,
    ready: settings !== null,
    saving,
    error,
    setShowAll,
  };
}
