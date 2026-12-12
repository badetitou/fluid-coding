import { useCallback, useEffect, useRef, useState } from 'react';
import type { Now } from '@fluid-coding/contracts';
import { nowApi } from '../../api/now';
import { agentTurnFinishedEvent, taskCreatedEvent, taskWorkStartedEvent } from '../../lib/agentEvents';
import { NOW_POLL_MS, shouldPoll, shouldRefetch } from './model';

export interface NowController {
  now: Now | null;
  /** True only until the first response (or failure) arrives. */
  loading: boolean;
  /** True while a refetch runs; the previous data stays visible. */
  refreshing: boolean;
  error: string | null;
  refetch(force?: boolean): void;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Loads `GET /api/now`, keeps it fresh on focus, after agent turns and by polling while the tab is
 * visible, and drops stale responses. One request is in flight at a time; a forced refetch that
 * arrives meanwhile runs right after it. `enabled=false` makes the hook inert (a provider owns it).
 */
export function useNowSource(enabled = true): NowController {
  const [now, setNow] = useState<Now | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const requestId = useRef(0);
  const lastFetchMs = useRef<number | null>(null);
  const inFlight = useRef(false);
  const rerun = useRef(false);

  const load = useCallback(function load(force: boolean): void {
    if (inFlight.current) {
      if (force) rerun.current = true;
      return;
    }
    const nowMs = Date.now();
    if (!shouldRefetch(lastFetchMs.current, nowMs, force)) return;
    inFlight.current = true;
    lastFetchMs.current = nowMs;
    const id = ++requestId.current;
    setRefreshing(true);
    nowApi
      .get()
      .then((value) => {
        if (id !== requestId.current) return;
        setNow(value);
        setError(null);
      })
      .catch((failure: unknown) => {
        if (id !== requestId.current) return;
        setError(messageOf(failure));
      })
      .finally(() => {
        if (id !== requestId.current) return;
        inFlight.current = false;
        setRefreshing(false);
        setLoading(false);
        if (rerun.current) {
          rerun.current = false;
          load(true);
        }
      });
  }, []);

  useEffect(() => {
    if (!enabled) return;
    load(false);
    const onFocus = () => load(false);
    const onTurnFinished = () => load(false);
    window.addEventListener('focus', onFocus);
    const poll = window.setInterval(() => {
      if (shouldPoll(document.visibilityState)) load(false);
    }, NOW_POLL_MS);
    const onVisible = () => {
      if (shouldPoll(document.visibilityState)) load(false);
    };
    document.addEventListener('visibilitychange', onVisible);
    const onTaskCreated = () => load(true);
    const onTaskWorkStarted = () => load(true);
    window.addEventListener(agentTurnFinishedEvent, onTurnFinished);
    window.addEventListener(taskCreatedEvent, onTaskCreated);
    window.addEventListener(taskWorkStartedEvent, onTaskWorkStarted);
    return () => {
      window.removeEventListener('focus', onFocus);
      window.clearInterval(poll);
      document.removeEventListener('visibilitychange', onVisible);
      window.removeEventListener(agentTurnFinishedEvent, onTurnFinished);
      window.removeEventListener(taskCreatedEvent, onTaskCreated);
      window.removeEventListener(taskWorkStartedEvent, onTaskWorkStarted);
      // Drop in-flight responses after unmount; reset the throttle so a remount (StrictMode) fetches.
      requestId.current++;
      lastFetchMs.current = null;
      inFlight.current = false;
      rerun.current = false;
    };
  }, [load, enabled]);

  const refetch = useCallback((force = false) => load(force), [load]);

  return { now, loading, refreshing, error, refetch };
}
