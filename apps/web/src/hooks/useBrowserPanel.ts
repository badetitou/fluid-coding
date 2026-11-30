import { useCallback, useEffect, useRef, useState } from 'react';
import { fetchBrowserPage, openBrowserPage } from '../api/browser';
import {
  initialBrowserPanel,
  openFailed,
  openSucceeded,
  startOpen,
  syncPage,
  typeAddress,
  type BrowserPanelState,
} from '../components/browser/model';

export interface BrowserPanelController {
  state: BrowserPanelState;
  onAddress(address: string): void;
  onOpen(): void;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : 'The browser request failed.';
}

/**
 * Owns the panel's URL state and its two server reads. The page is read on mount and again when a
 * chat run finishes, so a page an agent opened during the run shows up without polling.
 */
export function useBrowserPanel(running: boolean): BrowserPanelController {
  const [state, setState] = useState<BrowserPanelState>(initialBrowserPanel);
  const wasRunning = useRef(running);

  const refresh = useCallback(() => {
    fetchBrowserPage().then(
      (page) => setState((current) => syncPage(current, page)),
      (error: unknown) => setState((current) => openFailed(current, messageOf(error))),
    );
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    if (wasRunning.current && !running) refresh();
    wasRunning.current = running;
  }, [running, refresh]);

  const onAddress = useCallback((address: string) => {
    setState((current) => typeAddress(current, address));
  }, []);

  const onOpen = useCallback(() => {
    const next = startOpen(state);
    setState(next.state);
    if (next.url === null) return;
    openBrowserPage(next.url).then(
      (page) => setState((current) => openSucceeded(current, page)),
      (error: unknown) => setState((current) => openFailed(current, messageOf(error))),
    );
  }, [state]);

  return { state, onAddress, onOpen };
}
