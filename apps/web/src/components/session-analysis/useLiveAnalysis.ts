import { useEffect, useRef, useState } from 'react';
import type { LayoutDirection, SessionGraph } from '@fluid-coding/contracts';
import { fetchSessionAnalysis } from '../../api/coding';
import { ERROR_RETRY_MS, nextIdleCount, pollDelay } from '../../lib/liveGraph';

export interface LiveAnalysis {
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
): LiveAnalysis {
  const [held, setHeld] = useState<Held | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latest = useRef<SessionGraph | null>(null);
  const latestKey = useRef('');

  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let idle = 0;
    setError(null);
    if (!idsKey) {
      latest.current = null;
      latestKey.current = '';
      setHeld(null);
      return;
    }
    if (latestKey.current !== idsKey) {
      latest.current = null;
      latestKey.current = idsKey;
      setHeld(null);
    }
    const ids = idsKey.split(',');
    const expand = expandKey ? expandKey.split(',') : [];

    const poll = () => {
      fetchSessionAnalysis(ids, expand, direction).then(
        (value) => {
          if (!active) return;
          idle = nextIdleCount(idle, latest.current, value);
          if (latest.current === null || idle === 0) setHeld({ key: idsKey, graph: value });
          latest.current = value;
          setError(null);
          timer = setTimeout(poll, pollDelay(idle));
        },
        (reason: unknown) => {
          if (!active) return;
          setError(reason instanceof Error ? reason.message : 'analysis request failed');
          timer = setTimeout(poll, ERROR_RETRY_MS);
        },
      );
    };
    poll();
    return () => {
      active = false;
      if (timer) clearTimeout(timer);
    };
  }, [idsKey, expandKey, direction]);

  const graph = held && held.key === idsKey ? held.graph : null;
  return { graph, error, loading: !!idsKey && !graph && !error, live: !!idsKey };
}
