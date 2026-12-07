import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  applyOps,
  reviewProgressApi,
  type ReviewProgress,
  type ReviewProgressOp,
} from '../../api/reviewProgress';
import type { ProgressMap, ProgressStatus } from './model';

type Load =
  | { phase: 'loading' }
  | { phase: 'error'; message: string }
  | { phase: 'ready'; state: ReviewProgress };

export interface ReviewProgressHandle {
  phase: Load['phase'];
  /** Load failure, or the last refused write (the marks are rolled back). */
  error: string | null;
  recovered: boolean;
  statuses: ProgressMap;
  apply(ops: ReviewProgressOp[]): void;
  retry(): void;
}

const message = (cause: unknown): string => (cause instanceof Error ? cause.message : 'Request failed');

/** Reads and writes the reviewer's marks. Writes show at once and roll back if the server refuses them. */
export function useReviewProgress(paths: readonly string[]): ReviewProgressHandle {
  const [load, setLoad] = useState<Load>({ phase: 'loading' });
  const [writeError, setWriteError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const latest = useRef<ReviewProgress | null>(null);
  const confirmed = useRef<ReviewProgress | null>(null);
  const pending = useRef(0);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const seed = useRef(paths);
  seed.current = paths;

  useEffect(() => {
    let live = true;
    setLoad({ phase: 'loading' });
    reviewProgressApi.get(seed.current).then(
      (state) => {
        if (!live) return;
        latest.current = state;
        confirmed.current = state;
        setLoad({ phase: 'ready', state });
      },
      (cause: unknown) => live && setLoad({ phase: 'error', message: message(cause) }),
    );
    return () => {
      live = false;
    };
  }, [attempt]);

  const apply = useCallback((ops: ReviewProgressOp[]) => {
    const current = latest.current;
    if (!current || ops.length === 0) return;
    setWriteError(null);
    const optimistic = applyOps(current, ops);
    latest.current = optimistic;
    setLoad({ phase: 'ready', state: optimistic });
    pending.current += 1;
    // Writes go one at a time so each carries the revision the server just confirmed.
    queue.current = queue.current.then(async () => {
      try {
        const state = await reviewProgressApi.apply(ops, confirmed.current?.revision ?? current.revision);
        confirmed.current = state;
        if (pending.current === 1) {
          latest.current = state;
          setLoad({ phase: 'ready', state });
        }
      } catch (cause: unknown) {
        const back = confirmed.current ?? current;
        latest.current = back;
        setLoad({ phase: 'ready', state: back });
        setWriteError(message(cause));
      } finally {
        pending.current -= 1;
      }
    });
  }, []);

  const state = load.phase === 'ready' ? load.state : null;
  const statuses = useMemo<ProgressMap>(() => {
    const map = new Map<string, ProgressStatus>();
    for (const file of state?.files ?? []) map.set(file.path, file.status);
    return map;
  }, [state]);

  return {
    phase: load.phase,
    error: load.phase === 'error' ? load.message : writeError,
    recovered: state?.recovered ?? false,
    statuses,
    apply,
    retry: () => setAttempt((count) => count + 1),
  };
}
