import { announceConversationHandoff, announceOpenDock } from '../lib/agentEvents';
import { useNow } from '../pages/now/useNow';
import { AmbientRailView } from './AmbientRailView';
import { dispatchAction } from './railModel';

const dispatcher = { handoff: announceConversationHandoff, openDock: announceOpenDock };

/** Connects the rail to the shared `/api/now` and the dock events; no request of its own. */
export function AmbientRail() {
  const { now, loading, error, refetch } = useNow();
  return (
    <AmbientRailView
      now={now}
      loading={loading}
      error={error}
      onAction={(action, item) => dispatchAction(action, item, dispatcher)}
      onRetry={() => refetch(true)}
    />
  );
}
