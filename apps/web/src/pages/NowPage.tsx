import { lazy, Suspense, useMemo, useRef } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { useChatSettings } from '../hooks/useChatSettings';
import { NowChat } from '../components/now/NowChat';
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
  const { repo, sessions } = useWorkspace();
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
  const steps = getStartedSteps(now, chatSettings.settings, sessions.length);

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
        </div>
      ) : null}
    </div>
  );
}
