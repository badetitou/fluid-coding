import { useCallback, useEffect, useRef, useState } from 'react';
import type { Now } from '@fluid-coding/contracts';
import { nowApi } from '../../api/now';
import { agentTurnFinishedEvent, taskCreatedEvent, taskWorkStartedEvent } from '../../lib/agentEvents';
import { shouldRefetch } from './model';

interface NowController {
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

/** Loads `GET /api/now`, keeps it fresh on focus and after agent turns, and drops stale responses. */
export function useNow(): NowController {
  const [now, setNow] = useState<Now | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const requestId = useRef(0);
  const lastFetchMs = useRef<number | null>(null);

  const load = useCallback((force: boolean) => {
    const nowMs = Date.now();
    if (!shouldRefetch(lastFetchMs.current, nowMs, force)) return;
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
        setRefreshing(false);
        setLoading(false);
      });
  }, []);

  useEffect(() => {
    load(false);
    const onFocus = () => load(false);
    const onTurnFinished = () => load(false);
    window.addEventListener('focus', onFocus);
    const onTaskCreated = () => load(true);
    const onTaskWorkStarted = () => load(true);
    window.addEventListener(agentTurnFinishedEvent, onTurnFinished);
    window.addEventListener(taskCreatedEvent, onTaskCreated);
    window.addEventListener(taskWorkStartedEvent, onTaskWorkStarted);
    return () => {
      window.removeEventListener('focus', onFocus);
      window.removeEventListener(agentTurnFinishedEvent, onTurnFinished);
      window.removeEventListener(taskCreatedEvent, onTaskCreated);
      window.removeEventListener(taskWorkStartedEvent, onTaskWorkStarted);
      // Drop in-flight responses after unmount; reset the throttle so a remount (StrictMode) fetches.
      requestId.current++;
      lastFetchMs.current = null;
    };
  }, [load]);

  const refetch = useCallback((force = false) => load(force), [load]);

  return { now, loading, refreshing, error, refetch };
}
