import { createTaskWithSubtasks, SubtaskCreationError } from '../../lib/taskCreation';
import { creationNotice } from '../../lib/tasks';
import { api } from '../../api/tasks';

/** The part of the task API the composer uses; tests pass a fake. */
export type TaskApi = Pick<typeof api, 'mode' | 'intakeTask' | 'createTask'>;

import { canCreate, canSend, composerReducer, initialComposerState, type ComposerEvent, type ComposerState } from './taskComposer';

export interface ComposerRunner {
  getState(): ComposerState;
  subscribe(listener: () => void): () => void;
  readonly offline: boolean;
  /** Replaced on each render by the hook, so the latest callback runs after a create. */
  onCreated: () => void;
  setInput(value: string): void;
  send(): void;
  create(): void;
  discard(): void;
}

/**
 * The composer's effects, without React: the reducer decides, the API is called here, and results
 * come back as events. A synchronous state update means a second send in the same tick is refused.
 */
export function createComposerRunner(client: TaskApi, initialOnCreated: () => void): ComposerRunner {
  let state: ComposerState = initialComposerState;
  const listeners = new Set<() => void>();
  const offline = client.mode === 'mock';

  const dispatch = (event: ComposerEvent): void => {
    state = composerReducer(state, event);
    listeners.forEach((listener) => listener());
  };

  const runner: ComposerRunner = {
    getState: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    offline,
    onCreated: initialOnCreated,
    setInput: (value) => dispatch({ type: 'input', value }),
    send() {
      if (!canSend(state.input, state.phase, offline)) return;
      dispatch({ type: 'send', offline });
      const request = state.request;
      const messages = state.messages;
      client.intakeTask(messages).then(
        (reply) => dispatch({ type: 'intake-ok', request, reply }),
        (cause: unknown) =>
          dispatch({
            type: 'intake-fail',
            request,
            message: cause instanceof Error ? cause.message : 'the intake failed',
          }),
      );
    },
    create() {
      if (!canCreate(state.phase, state.draft) || !state.draft) return;
      const draft = state.draft;
      dispatch({ type: 'create' });
      createTaskWithSubtasks(client, { title: draft.title, body: draft.body, source: 'auto', labels: [] }, draft.subtasks)
        .then((task) => {
          dispatch({ type: 'create-ok', text: creationNotice(task), key: task.key });
          runner.onCreated();
        })
        .catch((cause: unknown) => {
          const parentCreated = cause instanceof SubtaskCreationError;
          dispatch({
            type: 'create-fail',
            message: cause instanceof Error ? cause.message : 'failed to create task',
            parentCreated,
          });
          if (parentCreated) runner.onCreated();
        });
    },
    discard: () => dispatch({ type: 'discard' }),
  };
  return runner;
}
