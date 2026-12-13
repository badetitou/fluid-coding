import { useEffect, useRef, useState } from 'react';
import type { LayoutDirection, SessionGraph } from '@fluid-coding/contracts';
import { fetchSessionAnalysis } from '../../api/coding';
import { ApiRequestError } from '../../api/client';
import { ERROR_RETRY_MS, nextIdleCount, pollDelay, shouldRetryAfterError } from '../../lib/liveGraph';

interface LiveAnalysis {
  graph: SessionGraph | null;
  error: string | null;
  /** True only while there is no graph yet for the current selection. */
  loading: boolean;
  /** True while a selection is present: the page keeps re-fetching. */
  live: boolean;
}

interface Held {
  key: string;
  graph: SessionGraph;
}

/**
 * Fetches the analysis and keeps re-fetching: every second while it changes, every 3 s once it
 * has been idle for a while, and 3 s after an error (the last graph stays on screen).
 * Requests never overlap and a changed selection cancels the loop and drops the old graph.
 * Expanding or collapsing refetches without unloading the current graph.
 */
export function useLiveAnalysis(
  idsKey: string,
  expandKey: string,
  direction: LayoutDirection = 'down',
  parent = '',
): LiveAnalysis {
  // A parent ticket is a selection of its own: switching it drops the old graph like new ids do.
  const selection = parent ? `parent:${parent}` : idsKey;
  const [held, setHeld] = useState<Held | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latest = useRef<SessionGraph | null>(null);
  const latestKey = useRef('');

  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let idle = 0;
    setError(null);
    if (!selection) {
      latest.current = null;
      latestKey.current = '';
      setHeld(null);
      return;
    }
    if (latestKey.current !== selection) {
      latest.current = null;
      latestKey.current = selection;
      setHeld(null);
    }
    const ids = parent ? [] : idsKey.split(',');
    const expand = expandKey ? expandKey.split(',') : [];

    const poll = () => {
      fetchSessionAnalysis(ids, expand, direction, parent).then(
        (value) => {
          if (!active) return;
          idle = nextIdleCount(idle, latest.current, value);
          if (latest.current === null || idle === 0) setHeld({ key: selection, graph: value });
          latest.current = value;
          setError(null);
          timer = setTimeout(poll, pollDelay(idle));
        },
        (reason: unknown) => {
          if (!active) return;
          setError(reason instanceof Error ? reason.message : 'analysis request failed');
          const status = reason instanceof ApiRequestError ? reason.status : null;
          if (shouldRetryAfterError(status)) timer = setTimeout(poll, ERROR_RETRY_MS);
        },
      );
    };
    poll();
    return () => {
      active = false;
      if (timer) clearTimeout(timer);
    };
  }, [idsKey, expandKey, direction, parent, selection]);

  const graph = held && held.key === selection ? held.graph : null;
  return { graph, error, loading: !!selection && !graph && !error, live: !!selection };
}
