import { useCallback, useState, useSyncExternalStore } from 'react';
import type { AttachmentRef, ChatSession } from '@fluid-coding/contracts';
import { api } from '../../api/tasks';
import { usePendingTurnPolling } from '../../hooks/usePendingTurnPolling';
import type { ComposerState } from './taskComposer';
import { createComposerRunner, type TaskApi } from './composerRunner';

export interface TaskComposerController extends ComposerState {
  offline: boolean;
  setInput(value: string): void;
  send(): void;
  answerQuestions(answer: string): void;
  create(): void;
  discard(): void;
}

/** React binding of the composer runner: the state lives outside React, the hook only subscribes. */
export function useTaskComposer(onCreated: () => void, client: TaskApi = api, attachments: AttachmentRef[] = []): TaskComposerController {
  const [runner] = useState(() => createComposerRunner(client, onCreated));
  runner.onCreated = onCreated;
  runner.attachments = attachments;
  const state = useSyncExternalStore(runner.subscribe, runner.getState, runner.getState);

  // The same timer the dock uses follows this conversation: the turn is shown while it streams,
  // and only the settled turn is parsed into a draft.
  const onProgress = useCallback((session: ChatSession) => { runner.intakeProgress(session.turns); }, [runner]);
  const onSettled = useCallback((session: ChatSession) => { runner.intakeSettled(session); }, [runner]);
  const onError = useCallback((message: string) => { runner.intakeFailed(message); }, [runner]);
  usePendingTurnPolling({
    conversationId: state.conversationId,
    pending: state.phase === 'asking' && !!state.conversationId,
    onProgress,
    onSettled,
    onError,
  });

  return {
    ...state,
    offline: runner.offline,
    setInput: runner.setInput,
    send: runner.send,
    answerQuestions: runner.answerQuestions,
    create: runner.create,
    discard: runner.discard,
  };
}
