import { useEffect, useRef, useState } from 'react';
import type { SessionGraph } from '@fluid-coding/contracts';
import { fetchSessionAnalysis } from '../../api/coding';
import { nextIdleCount, POLL_INTERVAL_MS, shouldPoll } from '../../lib/liveGraph';

export interface LiveAnalysis {
  graph: SessionGraph | null;
  error: string | null;
  loading: boolean;
  /** True while the page keeps re-fetching. */
  live: boolean;
}

/**
 * Fetches the analysis and keeps re-fetching about every second while it keeps changing.
 * Requests never overlap (the next one is scheduled after the previous settles) and a changed
 * selection cancels the loop. Only the first fetch shows the loading state.
 */
export function useLiveAnalysis(idsKey: string, expandKey: string): LiveAnalysis {
  const [graph, setGraph] = useState<SessionGraph | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [live, setLive] = useState(false);
  const latest = useRef<SessionGraph | null>(null);

  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let idle = 0;
    latest.current = null;
    if (!idsKey) {
      setGraph(null);
      setError(null);
      setLoading(false);
      setLive(false);
      return;
    }
    const ids = idsKey.split(',');
    const expand = expandKey ? expandKey.split(',') : [];
    setLoading(true);
    setError(null);
    setLive(false);

    const poll = (first: boolean) => {
      fetchSessionAnalysis(ids, expand)
        .then(
          (value) => {
            if (!active) return;
            idle = nextIdleCount(idle, latest.current, value);
            const changed = latest.current === null || idle === 0;
            latest.current = value;
            if (changed) setGraph(value);
            setError(null);
            const again = shouldPoll(idle);
            setLive(again);
            if (again) timer = setTimeout(() => poll(false), POLL_INTERVAL_MS);
          },
          (reason: unknown) => {
            if (!active) return;
            setError(reason instanceof Error ? reason.message : 'analysis request failed');
            setLive(false);
          },
        )
        .finally(() => {
          if (active && first) setLoading(false);
        });
    };
    poll(true);
    return () => {
      active = false;
      if (timer) clearTimeout(timer);
    };
  }, [idsKey, expandKey]);

  return { graph, error, loading, live };
}
