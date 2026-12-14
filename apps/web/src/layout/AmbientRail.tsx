import { useNavigate } from 'react-router-dom';
import { announceConversationHandoff } from '../lib/agentEvents';
import { useNow } from '../pages/now/useNow';
import { AmbientRailView } from './AmbientRailView';
import { dispatchAction } from './railModel';

/** Connects the rail to the shared `/api/now`, the dock events and the router; no request of its own. */
export function AmbientRail() {
  const { now, loading, error, refetch } = useNow();
  const navigate = useNavigate();
  return (
    <AmbientRailView
      now={now}
      loading={loading}
      error={error}
      onAction={(action, item) => dispatchAction(action, item, { handoff: announceConversationHandoff, navigate }, now)}
      onRetry={() => refetch(true)}
    />
  );
}
