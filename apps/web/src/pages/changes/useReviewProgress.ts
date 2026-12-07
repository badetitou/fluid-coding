import { useEffect, useMemo, useRef, useState } from 'react';
import { reviewProgressApi, type ReviewProgressOp } from '../../api/reviewProgress';
import type { ProgressMap, ProgressStatus } from './model';
import { createProgressStore, type ProgressSnapshot } from './progressStore';

export interface ReviewProgressHandle {
  phase: ProgressSnapshot['phase'];
  error: string | null;
  recovered: boolean;
  statuses: ProgressMap;
  apply(ops: ReviewProgressOp[]): void;
  retry(): void;
}

/** Binds the progress store (see progressStore.ts) to React state. */
export function useReviewProgress(paths: readonly string[]): ReviewProgressHandle {
  const [snapshot, setSnapshot] = useState<ProgressSnapshot>({ phase: 'loading', error: null, state: null });
  const seed = useRef(paths);
  seed.current = paths;
  const store = useMemo(
    () =>
      createProgressStore(
        {
          load: () => reviewProgressApi.get(seed.current),
          save: (ops, ifRevision) => reviewProgressApi.apply(ops, ifRevision),
        },
        setSnapshot,
      ),
    [],
  );

  useEffect(() => {
    void store.load();
  }, [store]);

  const state = snapshot.state;
  const statuses = useMemo<ProgressMap>(() => {
    const map = new Map<string, ProgressStatus>();
    for (const file of state?.files ?? []) map.set(file.path, file.status);
    return map;
  }, [state]);

  return {
    phase: snapshot.phase,
    error: snapshot.error,
    recovered: state?.recovered ?? false,
    statuses,
    apply: store.apply,
    retry: () => void store.load(),
  };
}
