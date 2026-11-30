import { useState } from 'react';
import { api } from '../api/tasks';
import { requestMergeConflictFix } from '../lib/mergeConflict';

/** Task keys with a fix request in flight. Module-level, so a remount does not lose a pending request. */
const pendingKeys = new Set<string>();

export interface MergeConflictFixState {
  pending: boolean;
  error: string | null;
  request: () => Promise<void>;
}

/** Posts the fix request for one task to its chat and reports whether it is pending or failed. */
export function useMergeConflictFix(taskKey: string): MergeConflictFixState {
  const [pending, setPending] = useState(() => pendingKeys.has(taskKey));
  const [error, setError] = useState<string | null>(null);
  const request = async (): Promise<void> => {
    setError(null);
    setPending(true);
    const result = await requestMergeConflictFix(taskKey, (key, text) => api.commentTask(key, text), pendingKeys);
    setPending(false);
    if (!result.ok) setError(result.message);
  };
  return { pending, error, request };
}
