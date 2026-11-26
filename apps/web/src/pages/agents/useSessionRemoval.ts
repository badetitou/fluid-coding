import { useState } from 'react';
import { codingApi } from '../../api/coding';
import { visibleSessions } from './model';

/**
 * Forgets agent sessions from server memory, one at a time or all at once. A removed id is hidden
 * at once; the server answer is the only source of truth for what is actually forgotten.
 */
export function useSessionRemoval<T extends { id: string }>(sessions: readonly T[]) {
  const [removed, setRemoved] = useState<ReadonlySet<string>>(() => new Set());
  const [error, setError] = useState<string | null>(null);

  const remove = async (id: string): Promise<void> => {
    setError(null);
    try {
      const deleted = await codingApi.deleteAgentSession(id);
      setRemoved((current) => new Set(current).add(deleted));
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'unknown error');
    }
  };

  /** Hides the sessions listed now; a run recorded later has a new id and stays visible. */
  const clear = async (): Promise<void> => {
    setError(null);
    try {
      await codingApi.clearAgentSessions();
      setRemoved((current) => sessions.reduce((next, session) => next.add(session.id), new Set(current)));
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'unknown error');
    }
  };

  return { sessions: visibleSessions(sessions, removed), remove, clear, error };
}
