import { useEffect, useState } from 'react';
import { apiMode, getJson } from '../api/client';
import { errorMessage } from '../lib/agentWorkbench';
import {
  initialSettingsHealth,
  settingsHealthFromResponse,
  type SettingsHealthState,
} from './healthState';

/** Reads the server's own health once for the Settings header; mock mode never calls it. */
export function useSettingsHealth(): SettingsHealthState {
  const [state, setState] = useState<SettingsHealthState>(() => initialSettingsHealth(apiMode));

  useEffect(() => {
    if (apiMode === 'mock') return;
    let active = true;
    getJson<unknown>('/health').then(
      (body) => {
        if (active) setState(settingsHealthFromResponse(body));
      },
      (cause: unknown) => {
        if (active) setState({ kind: 'error', message: errorMessage(cause) });
      },
    );
    return () => {
      active = false;
    };
  }, []);

  return state;
}
