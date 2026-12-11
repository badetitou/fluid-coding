import { useEffect, useState } from 'react';
import { sessionTraceSchema, type SessionTrace } from '@fluid-coding/contracts';
import { apiMode, getJson } from '../../../api/client';
import { codingApi } from '../../../api/coding';
import { hasOpenSpans } from './model';

const POLL_MS = 2000;

export interface ActivitySessionState {
  trace: SessionTrace | null;
  /** The chat's newest turn has no answer yet (the trace alone cannot say for a transcript). */
  pending: boolean;
  loading: boolean;
  error: string | null;
}

const IDLE: ActivitySessionState = { trace: null, pending: false, loading: false, error: null };

async function loadTrace(id: string): Promise<SessionTrace> {
  if (apiMode === 'mock') return { sessions: [], spans: [] };
  const value = await getJson<unknown>(`/session-analysis/trace?ids=${encodeURIComponent(id)}`);
  return sessionTraceSchema.parse(value);
}

/** The newest turn's pending flag; an id that is no chat (an external agent session) is not pending. */
function loadPending(id: string): Promise<boolean> {
  return codingApi.chatSession(id).then(
    (chat) => chat.turns.at(-1)?.pending ?? false,
    () => false,
  );
}

/** Loads the trace (sessions and spans) of the session the Session analysis view selects with `ids`,
 *  and re-reads it every 2 s while a span is open or the newest turn is pending. The last trace stays
 *  on screen after an error. */
export function useActivitySession(id: string | null): ActivitySessionState {
  const [state, setState] = useState<ActivitySessionState>(id ? { ...IDLE, loading: true } : IDLE);

  useEffect(() => {
    if (!id) {
      setState(IDLE);
      return undefined;
    }
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    setState({ ...IDLE, loading: true });
    const load = () => {
      Promise.all([loadTrace(id), loadPending(id)]).then(
        ([trace, pending]) => {
          if (!active) return;
          setState({ trace, pending, loading: false, error: null });
          if (pending || hasOpenSpans(trace)) timer = setTimeout(load, POLL_MS);
        },
        (reason: unknown) => {
          if (!active) return;
          const error = reason instanceof Error ? reason.message : 'The activity could not be loaded.';
          setState((held) => ({ ...held, loading: false, error }));
        },
      );
    };
    load();
    return () => {
      active = false;
      if (timer) clearTimeout(timer);
    };
  }, [id]);

  return state;
}
