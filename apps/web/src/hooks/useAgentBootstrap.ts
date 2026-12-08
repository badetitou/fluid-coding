import { useEffect, type Dispatch } from 'react';
import type { GeneralSettingsView } from '@fluid-coding/contracts';
import { settingsApi } from '../api/settings';
import { errorMessage, type AgentWorkbenchAction } from '../lib/agentWorkbench';
import { generalSettingsChangedEvent } from '../settings/events';

/** Loads settings and sessions once, and follows live settings changes. */
export function useAgentBootstrap(
  dispatch: Dispatch<AgentWorkbenchAction>,
  reloadSessions: () => Promise<void>,
): void {
  useEffect(() => {
    let active = true;
    settingsApi
      .general()
      .then((view) => {
        if (active) dispatch({ type: 'settings', value: view });
      })
      .catch((error: unknown) => dispatch({ type: 'error', value: errorMessage(error) }));
    const onSettingsChanged = (event: Event) => {
      const view = (event as CustomEvent<GeneralSettingsView>).detail;
      if (view) dispatch({ type: 'settings', value: view });
    };
    window.addEventListener(generalSettingsChangedEvent, onSettingsChanged);
    void reloadSessions();
    return () => {
      active = false;
      window.removeEventListener(generalSettingsChangedEvent, onSettingsChanged);
    };
  }, [dispatch, reloadSessions]);
}
