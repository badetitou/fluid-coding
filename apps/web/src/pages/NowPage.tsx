import { useMemo } from 'react';
import { CircleAlert } from 'lucide-react';
import { Alert, AlertDescription } from '../components/ui/alert';
import { Button } from '../components/ui/button';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { useChatSettings } from '../hooks/useChatSettings';
import { announceNewTask } from '../lib/agentEvents';
import { NeedsYouBlock } from '../components/now/NeedsYouBlock';
import { GetStarted } from '../components/now/GetStarted';
import { getStartedSteps, showGetStarted } from './now/getStarted';
import { NextBlock } from '../components/now/NextBlock';
import { WorkingBlock } from '../components/now/WorkingBlock';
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
  const actions = useNowActions(refetch);
  // Captured once per successful load, so elapsed labels never re-render on a timer.
  const nowMs = useMemo(() => Date.now(), [now]);

  // "New task" opens the agent panel with Create a task selected: Home has no input of its own.
  const header = (
    <NowHeader title={now ? headerTitle(now) : 'Pick the next task'} refreshing={refreshing}
      onNewTask={announceNewTask} />
  );

  if (!now) {
    return (
      <div className="mx-auto flex w-full max-w-[1320px] min-w-0 flex-col gap-4.5">
        {header}
        <div className="flex min-w-0 flex-col gap-4.5">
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
    <div className="mx-auto flex w-full max-w-[1320px] min-w-0 flex-col gap-4.5">
      {header}
      <div className="flex min-w-0 flex-col gap-4.5">
        {error ? (
          <Alert variant="destructive" className="grid-cols-[1rem_1fr_auto] items-center px-3.5 py-2.5">
            <CircleAlert />
            <AlertDescription className="text-muted-foreground [overflow-wrap:anywhere]">Could not refresh Home: {error}</AlertDescription>
            <Button variant="outline" size="sm" onClick={() => refetch(true)}>
              Retry
            </Button>
          </Alert>
        ) : null}
        {actions.actionError ? (
          <Alert variant="destructive" className="px-3.5 py-2.5">
            <CircleAlert />
            <AlertDescription className="text-destructive [overflow-wrap:anywhere]">{actions.actionError}</AlertDescription>
          </Alert>
        ) : null}
        <div className="flex max-w-[860px] min-w-0 flex-col gap-3.5">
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
      </div>
    </div>
  );
}
