import { useEffect, useState } from 'react';
import { Navigate } from 'react-router-dom';
import { announceConversationHandoff, announceNewTask } from '../lib/agentEvents';
import {
  BOARD_FALLBACK, firstAction, firstActionPending, markFirstActionDone, type FirstAction,
} from './now/firstAction';
import { useNow } from './now/useNow';

/**
 * `/` has no page: the first visit of an app open goes to the first thing to do, any later visit to
 * the Board. The redirect replaces the history entry, so the back button never returns to `/`.
 */
export function HomeRedirect() {
  const { now, loading } = useNow();
  const [first] = useState(firstActionPending);
  const target: FirstAction | null = !first ? BOARD_FALLBACK : loading ? null : firstAction(now);
  const dock = target?.dock ?? null;
  const conversationId = dock?.kind === 'conversation' ? dock.conversationId : null;
  const intake = dock?.kind === 'intake';

  useEffect(() => {
    if (!target) return;
    markFirstActionDone();
    if (conversationId) announceConversationHandoff({ conversationId });
    else if (intake) announceNewTask();
  }, [target !== null, conversationId, intake]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!target) return <p className="sr-only" role="status">Finding what to do first…</p>;
  return <Navigate to={target.path} replace />;
}
