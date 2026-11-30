import { lazy, Suspense, useMemo, useRef } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { useChatSettings } from '../hooks/useChatSettings';
import { CurrentAgentCard } from '../components/now/CurrentAgentCard';
import { CurrentTaskCard } from '../components/now/CurrentTaskCard';
import { ModelHealthCard } from '../components/now/ModelHealthCard';
import { NextTaskCard } from '../components/now/NextTaskCard';
import { NowChat } from '../components/now/NowChat';
import { NowChatCardsPanel } from '../components/now/NowChatCardsPanel';
import { NowErrorBanner } from '../components/now/NowErrorBanner';
import { NowGrid } from '../components/now/NowGrid';
import { NowHeader } from '../components/now/NowHeader';
import { NowSkeleton } from '../components/now/NowSkeleton';
import { ReviewCard } from '../components/now/ReviewCard';
import { ReviewQueueCard } from '../components/now/ReviewQueueCard';
import { fieldError, headerTitle, startDisabledReason } from './now/model';
import { agentLabel, chatLayout, chatTitle, showBack } from './now/chatMode';
import { canAnswer, canSend } from './now/taskComposer';
import { useChatMode } from './now/useChatMode';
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
  const composerState = useTaskComposer(() => refetch(true));
  const chatSettings = useChatSettings();
  const page = useRef<HTMLDivElement>(null);
  const chatMode = useChatMode(page, composerState.messages.length);
  const layout = chatLayout(chatMode.mode);
  // The first accepted send starts the move to the chat view; the intake call itself is unchanged.
  const composer = {
    ...composerState,
    send: () => {
      if (canSend(composerState.input, composerState.phase, composerState.offline, composerState.questions.length)) {
        chatMode.enter();
      }
      composerState.send();
    },
    answerQuestions: (answer: string) => {
      if (canAnswer(composerState.questions, composerState.phase, composerState.offline)) chatMode.enter();
      composerState.answerQuestions(answer);
    },
  };
  // Captured once per successful load, so elapsed labels never re-render on a timer.
  const nowMs = useMemo(() => Date.now(), [now]);

  const header = (
    <NowHeader
      title={showBack(chatMode.mode)
        ? chatTitle(composer.messages.length)
        : now ? headerTitle(now) : 'Pick the next task'}
      refreshing={refreshing}
      chat={showBack(chatMode.mode)}
      onBack={chatMode.back}
    />
  );
  // The entry point stays usable even when /api/now is loading or failed.
  const composerBar = (
    <div className="now-composer" data-pinned={layout.pinned}>
      <Suspense fallback={<div className="home-composer-loading">Preparing the task bar…</div>}>
        <TaskComposer controller={composer} projectName={repo.name} chat={chatSettings}
          inChat={chatMode.mode !== 'now'} />
      </Suspense>
      {chatMode.mode === 'now' ? <NowChatCardsPanel onOpen={actions.openConversation} /> : null}
    </div>
  );
  const chatView = layout.showChat
    ? <NowChat controller={composer} agentLabel={agentLabel(chatSettings.settings)} />
    : null;

  if (!now) {
    return (
      <div className="now-page" ref={page} data-mode={chatMode.mode}>
        {header}
        {chatView}
        {composerBar}
        {layout.showCards ? (
          <div className="now-body">
            {loading ? (
              <NowSkeleton />
            ) : (
              <NowErrorBanner message={error ?? 'no response'} onRetry={() => refetch(true)} />
            )}
          </div>
        ) : null}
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
    <div className="now-page" ref={page} data-mode={chatMode.mode}>
      {header}
      {chatView}
      {composerBar}
      {layout.showCards ? (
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
          <NowGrid slots={cards} />
        </div>
      ) : null}
    </div>
  );
}
