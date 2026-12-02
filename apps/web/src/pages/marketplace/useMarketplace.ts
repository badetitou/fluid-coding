import { useCallback, useEffect, useState } from 'react';
import type { MarketplaceView } from '@fluid-coding/contracts';
import { installPlugin, marketplaceView, setPluginEnabled } from '../../api/marketplace';
import { errorMessage } from '../../lib/agentWorkbench';
import { withEnabled, withInstalled } from './model';

export interface MarketplaceState {
  view: MarketplaceView | null;
  loading: boolean;
  loadError: string | null;
  /** The plugin whose install or switch is running; its row is busy. */
  busyId: string | null;
  actionError: string | null;
  reload: () => void;
  install: (id: string) => void;
  setEnabled: (id: string, enabled: boolean) => void;
}

/** Loads the catalog view and runs install and enable/disable, one action at a time. */
export function useMarketplace(): MarketplaceState {
  const [view, setView] = useState<MarketplaceView | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    let live = true;
    setLoading(true);
    marketplaceView()
      .then((next) => {
        if (!live) return;
        setView(next);
        setLoadError(null);
      })
      .catch((cause: unknown) => {
        if (live) setLoadError(errorMessage(cause));
      })
      .finally(() => {
        if (live) setLoading(false);
      });
    return () => {
      live = false;
    };
  }, [revision]);

  const reload = useCallback(() => setRevision((current) => current + 1), []);

  const run = useCallback((id: string, work: () => Promise<void>) => {
    setBusyId(id);
    setActionError(null);
    work()
      .catch((cause: unknown) => setActionError(errorMessage(cause)))
      .finally(() => setBusyId(null));
  }, []);

  const install = useCallback(
    (id: string) => {
      run(id, () =>
        installPlugin(id).then((row) => setView((current) => (current ? withInstalled(current, row) : current))),
      );
    },
    [run],
  );

  const setEnabled = useCallback(
    (id: string, enabled: boolean) => {
      run(id, () =>
        setPluginEnabled(id, enabled).then((toggle) =>
          setView((current) => (current ? withEnabled(current, toggle.id, toggle.enabled) : current)),
        ),
      );
    },
    [run],
  );

  return { view, loading, loadError, busyId, actionError, reload, install, setEnabled };
}
