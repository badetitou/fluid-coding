import { useEffect, useRef, useState } from 'react';
import { Navigate } from 'react-router-dom';
import { announceConversationHandoff, announceNewTask } from '../lib/agentEvents';
import {
  BOARD_FALLBACK, FIRST_ACTION_TIMEOUT_MS, firstAction, firstActionPending, markFirstActionDone, type FirstAction,
} from './now/firstAction';
import { useNow } from './now/useNow';

/**
 * `/` has no page: the first visit of an app open goes to the first thing to do, any later visit to
 * the Board. The redirect replaces the history entry, so the back button never returns to `/`. A server
 * that does not answer within a few seconds counts as failed: the Board opens.
 */
export function HomeRedirect() {
  const { now, loading } = useNow();
  const [first] = useState(firstActionPending);
  const [timedOut, setTimedOut] = useState(false);
  const announced = useRef(false);

  useEffect(() => {
    const timer = window.setTimeout(() => setTimedOut(true), FIRST_ACTION_TIMEOUT_MS);
    return () => window.clearTimeout(timer);
  }, []);

  const target: FirstAction | null = !first || timedOut ? (loading ? BOARD_FALLBACK : firstAction(now))
    : loading ? null : firstAction(now);
  const dock = target?.dock ?? null;

  useEffect(() => {
    if (!target || announced.current) return;
    announced.current = true;
    markFirstActionDone();
    if (!first) return;
    if (dock?.kind === 'conversation') announceConversationHandoff({ conversationId: dock.conversationId });
    else if (dock?.kind === 'intake') announceNewTask();
  }, [target, dock, first]);

  if (!target) return <p className="sr-only" role="status">Finding what to do first…</p>;
  return <Navigate to={first ? target.path : BOARD_FALLBACK.path} replace />;
}
