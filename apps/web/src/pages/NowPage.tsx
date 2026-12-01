import { useMemo } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { useChatSettings } from '../hooks/useChatSettings';
import { announceNewTask } from '../lib/agentEvents';
import { NeedsYouBlock } from '../components/now/NeedsYouBlock';
import { GetStarted } from '../components/now/GetStarted';
import { getStartedSteps, showGetStarted } from './now/getStarted';
import { NextBlock } from '../components/now/NextBlock';
import { WorkingBlock } from '../components/now/WorkingBlock';
import { NowChatCardsPanel } from '../components/now/NowChatCardsPanel';
import { NowErrorBanner } from '../components/now/NowErrorBanner';
import { NowHeader } from '../components/now/NowHeader';
import { NowSkeleton } from '../components/now/NowSkeleton';
import { fieldError, headerTitle, startDisabledReason } from './now/model';
import { useNow } from './now/useNow';
import { useNowActions } from './now/useNowActions';

/** Home: what an agent is doing, what I am working on, what is next, what waits for review. */
export function NowPage() {
  const { sessions } = useWorkspace();
  const chatSettings = useChatSettings();
  const { now, loading, refreshing, error, refetch } = useNow();
  const actions = useNowActions(now, refetch);
  // Captured once per successful load, so elapsed labels never re-render on a timer.
  const nowMs = useMemo(() => Date.now(), [now]);

  // "New task" opens the agent panel with Create a task selected: Home has no input of its own.
  const header = (
    <NowHeader title={now ? headerTitle(now) : 'Pick the next task'} refreshing={refreshing}
      onNewTask={announceNewTask} />
  );

  if (!now) {
    return (
      <div className="now-page">
        {header}
        <div className="now-body">
          {loading ? (
            <NowSkeleton />
          ) : (
            <NowErrorBanner message={error ?? 'no response'} onRetry={() => refetch(true)} />
          )}
        </div>
      </div>
    );
  }

  const nextTask = now.nextTask;
  const steps = getStartedSteps(now, chatSettings.settings, sessions.length);

  return (
    <div className="now-page">
      {header}
      <div className="now-body">
        {error ? (
          <div className="now-notice" role="alert">
            <span>Could not refresh Home: {error}</span>
            <button type="button" className="btn btn-small" onClick={() => refetch(true)}>
              Retry
            </button>
          </div>
        ) : null}
        {actions.actionError ? (
          <p className="now-action-error" role="alert">
            {actions.actionError}
          </p>
        ) : null}
        <div className="now-blocks">
          {showGetStarted(steps) ? (
            <GetStarted steps={steps} nextKey={nextTask?.key ?? null}
              starting={actions.startingKey !== null} onStart={actions.startWork} />
          ) : null}
          <WorkingBlock
            agent={now.currentAgent}
            task={now.currentTask}
            error={fieldError(now, 'currentAgent')}
            nowMs={nowMs}
            onOpenConversation={actions.openConversation}
            onRetry={() => refetch(true)}
          />
          <NeedsYouBlock now={now} applyingId={actions.applyingId} onApply={actions.applyPatch} />
          <NextBlock
            task={nextTask}
            promote={now.currentTask === null}
            starting={actions.startingKey !== null}
            startDisabledReason={nextTask ? startDisabledReason(nextTask.source) : null}
            onStart={actions.startWork}
          />
        </div>
        <NowChatCardsPanel onOpen={actions.openConversation} />
      </div>
    </div>
  );
}
