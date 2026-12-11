import type { NeedsYouItem } from '@fluid-coding/contracts';
import { announceConversationHandoff, announceOpenDock } from '../lib/agentEvents';
import { useNow } from '../pages/now/useNow';
import { AmbientRailView } from './AmbientRailView';
import type { RailAction } from './railModel';

function run(action: RailAction, item: NeedsYouItem): void {
  if (action === 'answer' && item.kind === 'question') announceConversationHandoff({ conversationId: item.sessionId });
  else announceOpenDock();
}

/** Connects the rail to the shared `/api/now` and the dock events; no request of its own. */
export function AmbientRail() {
  const { now, loading, error, refetch } = useNow();
  return <AmbientRailView now={now} loading={loading} error={error} onAction={run} onRetry={() => refetch(true)} />;
}
