import { useCallback, useEffect, useState } from 'react';
import type { InspectResponse } from '@fluid-coding/contracts';
import { inspectApi } from '../api/inspect';
import { MAX_AUTO_RETRIES, classifyError, giveUp, retryDelay, type ErrorInfo } from './model';

export type Inspected =
  | { phase: 'loading' }
  | { phase: 'ready'; data: InspectResponse }
  | { phase: 'error'; info: ErrorInfo };

/** One `/api/inspect` answer for `key`. While the Model is indexing it asks again with a backoff. */
export function useInspectEntity(key: string): [Inspected, () => void] {
  const [result, setResult] = useState<Inspected>({ phase: 'loading' });
  const [round, setRound] = useState(0);
  const retry = useCallback(() => setRound((value) => value + 1), []);

  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const run = (attempt: number) => {
      inspectApi.get(key).then(
        (data) => live && setResult({ phase: 'ready', data }),
        (error: unknown) => {
          if (!live) return;
          const found = classifyError(error);
          const again = found.auto && attempt < MAX_AUTO_RETRIES;
          setResult({ phase: 'error', info: found.auto && !again ? giveUp(found) : found });
          if (again) timer = setTimeout(() => run(attempt + 1), retryDelay(attempt));
        },
      );
    };
    setResult({ phase: 'loading' });
    run(0);
    return () => {
      live = false;
      if (timer) clearTimeout(timer);
    };
  }, [key, round]);

  return [result, retry];
}
