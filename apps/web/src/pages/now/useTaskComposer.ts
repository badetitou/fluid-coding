import { useState, useSyncExternalStore } from 'react';
import { api } from '../../api/tasks';
import type { ComposerState } from './taskComposer';
import { createComposerRunner, type TaskApi } from './composerRunner';

export interface TaskComposerController extends ComposerState {
  offline: boolean;
  setInput(value: string): void;
  send(): void;
  create(): void;
  discard(): void;
}

/** React binding of the composer runner: the state lives outside React, the hook only subscribes. */
export function useTaskComposer(onCreated: () => void, client: TaskApi = api): TaskComposerController {
  const [runner] = useState(() => createComposerRunner(client, onCreated));
  runner.onCreated = onCreated;
  const state = useSyncExternalStore(runner.subscribe, runner.getState);
  return {
    ...state,
    offline: runner.offline,
    setInput: runner.setInput,
    send: runner.send,
    create: runner.create,
    discard: runner.discard,
  };
}
