import { useCallback, useEffect, useState } from 'react';
import { backoffDelay } from './model';

interface Answer {
  state: 'indexing' | 'ready' | 'unsupported' | 'failed';
  problem?: { code: string; message: string } | undefined;
}

export type Resource<T extends Answer> =
  | { phase: 'loading'; attempt: number }
  | { phase: 'indexing'; attempt: number }
  | { phase: 'ready'; data: T }
  | { phase: 'unsupported' | 'failed'; data: T }
  | { phase: 'error'; message: string };

/**
 * One Structure route with its four typed states. While the Model is `indexing` it asks again after an
 * exponential backoff (1 s up to 10 s) and reports the attempt count; `reload` restarts from scratch.
 * `enabled` false holds the request back (it stays `loading`), so a route can wait for a setting it needs.
 */
export function useStructureResource<T extends Answer>(
  load: () => Promise<T>,
  enabled = true,
): [Resource<T>, () => void] {
  const [resource, setResource] = useState<Resource<T>>({ phase: 'loading', attempt: 0 });
  const [round, setRound] = useState(0);
  const reload = useCallback(() => setRound((value) => value + 1), []);

  useEffect(() => {
    if (!enabled) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const run = (attempt: number) => {
      load().then(
        (data) => {
          if (!live) return;
          if (data.state === 'indexing') {
            setResource({ phase: 'indexing', attempt });
            timer = setTimeout(() => run(attempt + 1), backoffDelay(attempt));
          } else {
            setResource({ phase: data.state, data });
          }
        },
        (error: unknown) => {
          if (live) setResource({ phase: 'error', message: error instanceof Error ? error.message : String(error) });
        },
      );
    };
    setResource({ phase: 'loading', attempt: 0 });
    run(0);
    return () => {
      live = false;
      if (timer) clearTimeout(timer);
    };
  }, [load, round, enabled]);

  return [resource, reload];
}
