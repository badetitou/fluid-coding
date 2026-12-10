import type { AttachmentRef, ChatSession, ChatTurn } from '@fluid-coding/contracts';
import { createTaskSet, createTaskWithSubtasks, SetCreationError, SubtaskCreationError } from '../../lib/taskCreation';
import { errorMessage } from '../../lib/agentWorkbench';
import { creationNotice } from '../../lib/tasks';
import { api } from '../../api/tasks';

/** The part of the task API the composer uses; tests pass a fake. */
export type TaskApi = Pick<typeof api, 'mode' | 'intakeTask' | 'intakeResult' | 'createTask'>;

import {
  canAnswer, canCreate, canSend, composerReducer, initialComposerState,
  type ComposerEvent, type ComposerState,
} from './taskComposer';

interface ComposerRunner {
  getState(): ComposerState;
  subscribe(listener: () => void): () => void;
  readonly offline: boolean;
  /** Replaced on each render by the hook, so the latest callback runs after a create. */
  onCreated: () => void;
  /** Latest attachments from the composer UI; read when a run starts. */
  attachments: AttachmentRef[];
  setInput(value: string): void;
  send(): void;
  /** Sends a formatted question answer in the same durable conversation (#111). */
  answerQuestions(answer: string): void;
  /** The pending turn's live text and tools, stored for `NowChat` by the shared polling hook. */
  intakeProgress(turns: ChatTurn[]): void;
  /** The run settled: ask the server for the parsed reply, never read a draft from partial text. */
  intakeSettled(session: ChatSession): void;
  intakeFailed(message: string): void;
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

  /** A failed creation that left something behind must still refresh the Board, and never retry as a whole. */
  const createFailed = (cause: unknown, created: boolean): void => {
    dispatch({
      type: 'create-fail',
      message: cause instanceof Error ? cause.message : 'failed to create task',
      created,
    });
    if (created) runner.onCreated();
  };

  const createDraft = (draft: NonNullable<ComposerState['draft']>): void => {
    dispatch({ type: 'create' });
    createTaskWithSubtasks(client, { title: draft.title, body: draft.body, source: 'auto', labels: [] }, draft.subtasks)
      .then((task) => {
        dispatch({ type: 'create-ok', text: creationNotice(task), key: task.key });
        runner.onCreated();
      })
      .catch((cause: unknown) => createFailed(cause, cause instanceof SubtaskCreationError));
  };

  const createSet = (items: ComposerState['set']): void => {
    dispatch({ type: 'create' });
    createTaskSet(client, items)
      .then((tasks) => {
        const where = tasks.every((task) => task.source === 'local') ? ' in the local board' : '';
        dispatch({ type: 'create-ok', text: `Created ${tasks.length} issues${where}.`, key: tasks[0]?.key ?? '' });
        runner.onCreated();
      })
      .catch((cause: unknown) => createFailed(cause, cause instanceof SetCreationError && cause.created.length > 0));
  };

  /** Called after the reducer accepted a message or an answer: one durable run, one request id. */
  const startRun = (): void => {
    const request = state.request;
    const messages = state.messages;
    const thread = state.thread;
    const attachments = runner.attachments;
    client.intakeTask(messages, thread ?? undefined, state.set, attachments).then(
      (started) => dispatch({ type: 'intake-start', request, conversationId: started.conversationId }),
      (cause: unknown) => dispatch({ type: 'intake-fail', request, message: errorMessage(cause) }),
    );
  };

  const runner: ComposerRunner = {
    getState: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    offline,
    onCreated: initialOnCreated,
    attachments: [],
    setInput: (value) => dispatch({ type: 'input', value }),
    send() {
      if (!canSend(state.input, state.phase, offline, state.questions.length)) return;
      dispatch({ type: 'send', offline });
      startRun();
    },
    answerQuestions(answer) {
      if (!canAnswer(state.questions, state.phase, offline) || !answer.trim()) return;
      dispatch({ type: 'answer', content: answer, offline });
      startRun();
    },
    intakeProgress(turns) {
      if (state.phase !== 'asking') return;
      dispatch({ type: 'intake-progress', request: state.request, turns });
    },
    intakeSettled(session) {
      if (state.phase !== 'asking') return;
      const request = state.request;
      client.intakeResult(session.id).then(
        (reply) => dispatch({ type: 'intake-ok', request, reply }),
        (cause: unknown) =>
          dispatch({ type: 'intake-fail', request, message: errorMessage(cause) }),
      );
    },
    intakeFailed(message) {
      if (state.phase !== 'asking') return;
      dispatch({ type: 'intake-fail', request: state.request, message });
    },
    create() {
      if (!canCreate(state.phase, state.draft, state.set)) return;
      if (state.draft) createDraft(state.draft);
      else createSet(state.set);
    },
    discard: () => dispatch({ type: 'discard' }),
  };
  return runner;
}
