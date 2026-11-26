import { lazy, Suspense, useMemo } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { CurrentAgentCard } from '../components/now/CurrentAgentCard';
import { CurrentTaskCard } from '../components/now/CurrentTaskCard';
import { ModelHealthCard } from '../components/now/ModelHealthCard';
import { NextTaskCard } from '../components/now/NextTaskCard';
import { NowErrorBanner } from '../components/now/NowErrorBanner';
import { NowGrid } from '../components/now/NowGrid';
import { NowHeader } from '../components/now/NowHeader';
import { NowSkeleton } from '../components/now/NowSkeleton';
import { ReviewCard } from '../components/now/ReviewCard';
import { ReviewQueueCard } from '../components/now/ReviewQueueCard';
import { fieldError, headerTitle, startDisabledReason } from './now/model';
import { useNow } from './now/useNow';
import { useNowActions } from './now/useNowActions';
import { useTaskComposer } from './now/useTaskComposer';

// The shared chat field and settings schemas load with the task bar, not with the shell.
const TaskComposer = lazy(() => import('../components/now/TaskComposer')
  .then((module) => ({ default: module.TaskComposer })));

/** Home: what an agent is doing, what I am working on, what is next, what waits for review. */
export function NowPage() {
  const { repo } = useWorkspace();
  const { now, loading, refreshing, error, refetch } = useNow();
  const actions = useNowActions(now, refetch);
  const composer = useTaskComposer(() => refetch(true));
  // Captured once per successful load, so elapsed labels never re-render on a timer.
  const nowMs = useMemo(() => Date.now(), [now]);

  const header = (
    <NowHeader
      title={now ? headerTitle(now) : 'Pick the next task'}
      refreshing={refreshing}
    />
  );
  // The entry point stays usable even when /api/now is loading or failed.
  const composerBar = (
    <Suspense fallback={<div className="home-composer-loading">Preparing the task bar…</div>}>
      <TaskComposer controller={composer} projectName={repo.name} />
    </Suspense>
  );

  if (!now) {
    return (
      <div className="now-page">
        {header}
        {composerBar}
        {loading ? (
          <NowSkeleton />
        ) : (
          <NowErrorBanner message={error ?? 'no response'} onRetry={() => refetch(true)} />
        )}
      </div>
    );
  }

  const nextTask = now.nextTask;
  const cards = [
    <CurrentAgentCard
      agent={now.currentAgent}
      error={fieldError(now, 'currentAgent')}
      nowMs={nowMs}
      onOpenConversation={actions.openConversation}
      onOpenDock={actions.openDock}
      onRetry={() => refetch(true)}
    />,
    <CurrentTaskCard task={now.currentTask} nextTaskKey={nextTask?.key ?? null} />,
    <NextTaskCard
      task={nextTask}
      promote={now.currentTask === null}
      starting={actions.startingKey !== null}
      startDisabledReason={nextTask ? startDisabledReason(nextTask.source) : null}
      onStart={actions.startWork}
    />,
    <ReviewCard
      patches={now.toReview.patches}
      applyingId={actions.applyingId}
      onApply={actions.applyPatch}
    />,
    <ReviewQueueCard queue={now.reviewQueue} />,
    <ModelHealthCard
      warnings={now.warnings}
      health={now.modelHealth}
      error={fieldError(now, 'modelHealth')}
    />,
  ];

  return (
    <div className="now-page">
      {header}
      {composerBar}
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
      <NowGrid slots={cards} />
    </div>
  );
}
