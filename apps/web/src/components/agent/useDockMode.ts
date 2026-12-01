import { useCallback, useEffect, useRef, useState } from 'react';
import type { AgentTrustMode } from '@fluid-coding/contracts';
import { settingsApi } from '../../api/settings';
import { DEFAULT_DOCK_MODE, dockModeFromTrust, modeForConversation, runTrust, type DockMode } from './modeModel';

export interface DockModeController {
  mode: DockMode;
  /** The user (or an action such as New task) picked a mode: the project default no longer applies. */
  choose(mode: DockMode): void;
  /** A conversation is opened (Start work, handoff, History): leave Create a task for the agent chat. */
  showConversation(): void;
}

/**
 * The dock's one mode. It opens on Create a task, then on the project's default trust once the project
 * settings load, unless a mode was chosen meanwhile. Ask and auto set the agent chat's run trust.
 */
export function useDockMode(setTrust: (value: AgentTrustMode) => void): DockModeController {
  const [mode, setMode] = useState<DockMode>(DEFAULT_DOCK_MODE);
  const chosen = useRef(false);
  // Read by showConversation, which event listeners hold without re-subscribing on every mode change.
  const current = useRef(mode);
  current.current = mode;
  // The workbench hands a new setTrust each render; keep the latest without re-running the load.
  const trustSetter = useRef(setTrust);
  trustSetter.current = setTrust;

  const show = useCallback((next: DockMode) => {
    setMode(next);
    const trust = runTrust(next);
    if (trust) trustSetter.current(trust);
  }, []);

  useEffect(() => {
    let live = true;
    settingsApi.project()
      .then((view) => {
        if (live && !chosen.current) show(dockModeFromTrust(view.defaultTrust));
      })
      .catch((error: unknown) => {
        console.warn('fluid: could not read the project default mode; the dock stays on Create a task', error);
      });
    return () => { live = false; };
  }, [show]);

  const choose = useCallback((next: DockMode) => {
    chosen.current = true;
    show(next);
  }, [show]);

  const showConversation = useCallback(() => choose(modeForConversation(current.current)), [choose]);

  return { mode, choose, showConversation };
}
