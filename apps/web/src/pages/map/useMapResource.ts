import { useCallback, useEffect, useState } from 'react';
import type { TagsMapRequest } from '@fluid-coding/contracts';
import { tagsMapApi } from '../../api/tagsMap';
import { backoffDelay } from '../structure/model';
import { requestKey, type MapData } from './model';

export type MapResource =
  | { phase: 'idle' }
  | { phase: 'loading' }
  | { phase: 'indexing'; attempt: number }
  | { phase: 'ready' }
  | { phase: 'failed'; code: string; message: string }
  | { phase: 'error'; message: string };

/**
 * One question to the server, asked again whenever it changes. The last map that arrived stays in `map`
 * while a new answer loads, so expanding a box never blanks the canvas; a Model that is still `indexing`
 * is asked again after a backoff. `null` asks nothing and clears the map.
 */
export function useMapResource(request: TagsMapRequest | null): {
  resource: MapResource;
  map: MapData | null;
  reload: () => void;
} {
  const [resource, setResource] = useState<MapResource>({ phase: 'idle' });
  const [map, setMap] = useState<MapData | null>(null);
  const [round, setRound] = useState(0);
  const reload = useCallback(() => setRound((value) => value + 1), []);
  const key = requestKey(request);

  useEffect(() => {
    if (!request) {
      setResource({ phase: 'idle' });
      setMap(null);
      return undefined;
    }
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const run = (attempt: number) => {
      tagsMapApi.map(request).then(
        (answer) => {
          if (!live) return;
          if (answer.state === 'indexing') {
            setResource({ phase: 'indexing', attempt });
            timer = setTimeout(() => run(attempt + 1), backoffDelay(attempt));
          } else if (answer.state === 'ready' && answer.map) {
            setMap(answer.map);
            setResource({ phase: 'ready' });
          } else {
            const problem = answer.problem;
            setResource({ phase: 'failed', code: problem?.code ?? answer.state, message: problem?.message ?? 'no detail from the server' });
          }
        },
        (error: unknown) => {
          if (live) setResource({ phase: 'error', message: error instanceof Error ? error.message : String(error) });
        },
      );
    };
    setResource({ phase: 'loading' });
    run(0);
    return () => {
      live = false;
      if (timer) clearTimeout(timer);
    };
    // The request is rebuilt on every render; its serialised form (`key`) identifies the question.
  }, [key, round]);

  return { resource, map, reload };
}
