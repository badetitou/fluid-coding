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

  useEffect(() => {
    if (apiMode !== 'server') return;
    let active = true;
    setStatus(null);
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
  }, [location.key]);

  if (apiMode === 'server' && status === null) {
    return <div className="launch-loading" role="status">Opening fluid-coding…</div>;
  }
  if (shouldOpenWelcome(location.pathname, status)) {
    return <Navigate to="/welcome" replace />;
  }
  if (shouldOpenSetup(location.pathname, status)) {
    return <Navigate to="/setup" replace />;
  }
  return <>{children}</>;
}
