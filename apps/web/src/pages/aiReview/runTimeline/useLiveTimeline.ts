import { useEffect, useRef, useState } from 'react';
import type { CatDataset, CatTimelineErrorCode } from '@fluid-coding/contracts';
import { fetchTimelineDataset, TimelineUnavailableError } from '../../../api/timeline';
import { ERROR_RETRY_MS, nextIdleWhen, pollDelay } from '../../../lib/livePolling';
import { datasetKey } from './model';

export interface LiveTimeline {
  dataset: CatDataset | null;
  /** The server has nothing to draw for this selection, and why. */
  unavailable: CatTimelineErrorCode | null;
  error: string | null;
  /** True only while there is no answer yet for the current selection. */
  loading: boolean;
  /** True while a selection is present: the page keeps re-fetching. */
  live: boolean;
}

interface Held {
  key: string;
  dataset: CatDataset | null;
  unavailable: CatTimelineErrorCode | null;
}

/**
 * Fetches the timeline dataset and keeps re-fetching: 1 s while it changes, 3 s once idle and 3 s
 * after an error (the last dataset stays). Requests never overlap; a new selection drops the old data.
 * A dataset that only differs by `built` keeps the same object, so the viewer is not fed again.
 */
export function useLiveTimeline(idsKey: string): LiveTimeline {
  const [held, setHeld] = useState<Held | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** The key of the dataset held, stringified once when it arrived. */
  const latestKey = useRef<string | null>(null);

  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let idle = 0;
    let lastCode: CatTimelineErrorCode | null = null;
    latestKey.current = null;
    setError(null);
    setHeld(null);
    if (!idsKey) return undefined;
    const ids = idsKey.split(',');

    const poll = () => {
      fetchTimelineDataset(ids).then(
        (value) => {
          if (!active) return;
          lastCode = null;
          const key = datasetKey(value);
          idle = nextIdleWhen(idle, latestKey.current === key);
          if (latestKey.current === null || idle === 0) {
            latestKey.current = key;
            setHeld({ key: idsKey, dataset: value, unavailable: null });
          }
          setError(null);
          timer = setTimeout(poll, pollDelay(idle));
        },
        (reason: unknown) => {
          if (!active) return;
          if (reason instanceof TimelineUnavailableError) {
            // A refusal is an answer: it replaces the old data, and the run may start to have timing.
            latestKey.current = null;
            idle = lastCode === reason.code ? idle + 1 : 0;
            lastCode = reason.code;
            setHeld({ key: idsKey, dataset: null, unavailable: reason.code });
            setError(reason.code === 'out_of_range' ? reason.message : null);
            timer = setTimeout(poll, pollDelay(idle));
            return;
          }
          setError(reason instanceof Error ? reason.message : 'timeline request failed');
          timer = setTimeout(poll, ERROR_RETRY_MS);
        },
      );
    };
    poll();
    return () => {
      active = false;
      if (timer) clearTimeout(timer);
    };
  }, [idsKey]);

  const current = held && held.key === idsKey ? held : null;
  return {
    dataset: current?.dataset ?? null,
    unavailable: current?.unavailable ?? null,
    error,
    loading: !!idsKey && !current && !error,
    live: !!idsKey,
  };
}
