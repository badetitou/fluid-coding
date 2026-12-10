import { useEffect, useState, type ReactNode } from 'react';
import { Navigate, useLocation } from 'react-router-dom';
import type { SetupStatus } from '@fluid-coding/contracts';
import { apiMode } from '../api/client';
import { setupApi } from '../api/setup';
import { setupUnavailableStatus, shouldOpenSetup, shouldOpenWelcome } from './firstRun';

/** Sends a fresh install to /setup, then gets out of the way once a project is active. */
export function FirstRunGate({ children }: { children: ReactNode }) {
  const location = useLocation();
  const [status, setStatus] = useState<SetupStatus | null>(null);

  // Read the status once per document. A router navigation gets a new location identity on every
  // panel change, which cleared the status, remounted the whole workspace and replayed its loading
  // screen. Setup apply and welcome activation already use a full page load, so they get fresh data.
  useEffect(() => {
    if (apiMode !== 'server') return;
    let active = true;
    setupApi.status().then(
      (value) => {
        if (active) setStatus(value);
      },
      () => {
        if (active) setStatus(setupUnavailableStatus);
      },
    );
    return () => {
      active = false;
    };
  }, []);

  if (apiMode === 'server' && status === null) {
    return <div className="grid min-h-dvh place-items-center bg-background text-sm text-muted-foreground" role="status">
        Opening fluid-coding…
      </div>;
  }
  if (shouldOpenWelcome(location.pathname, status)) {
    return <Navigate to="/welcome" replace />;
  }
  if (shouldOpenSetup(location.pathname, status)) {
    return <Navigate to="/setup" replace />;
  }
  return <>{children}</>;
}
