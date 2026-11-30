import { describe, expect, it } from 'vitest';
import type {
  ChatSession, ChatTurn, Task, TaskDraft, TaskIntakeDraft, TaskIntakeReply, TaskIntakeSetItem, TaskIntakeStart,
} from '@fluid-coding/contracts';
import { taskSchema } from '@fluid-coding/contracts';
import { createComposerRunner, type TaskApi } from './composerRunner';

const draft: TaskIntakeDraft = { title: 'Export CSV', body: '## Context', subtasks: ['Parse'] };
const proposal: TaskIntakeReply = { reply: 'Draft ready.', draft, set: null, questions: null };
const questionReply: TaskIntakeReply = {
  reply: 'Which screen?',
  draft: null,
  set: null,
  questions: [{
    id: 'q1',
    items: [{
      key: 'screen', header: 'Screen', question: 'Where should it live?',
      multiple: false, custom: false,
      options: [
        { value: 'board', label: 'Task board', description: '' },
        { value: 'home', label: 'Now', description: '' },
      ],
    }],
  }],
};
const start: TaskIntakeStart = { conversationId: 'chat-intake-1', agent: 'fluid' };
const settled = (id = start.conversationId) =>
  ({ id, turns: [{ pending: false }] }) as unknown as ChatSession;
const streaming: ChatTurn[] = [{ prompt: 'Export CSV', messages: ['Reading the brief'], tools: [], pending: true }] as unknown as ChatTurn[];

function taskFor(input: TaskDraft, key: string): Task {
  return taskSchema.parse({
    version: 1,
    key,
    source: key.startsWith('local') ? 'local' : 'github',
    title: input.title,
    body: input.body,
    parent: input.parent,
    labels: input.labels,
    createdAt: '2026-11-26T10:00:00Z',
    updatedAt: '2026-11-26T10:00:00Z',
  });
}

/** A fake API whose start, result and creation resolve when the test says so. */
function fakeApi(options: {
  mode?: 'server' | 'mock';
  createFailsOn?: number;
  resultFails?: boolean;
  reply?: TaskIntakeReply;
  replies?: TaskIntakeReply[];
} = {}) {
  const intakeCalls: number[] = [];
  const intakeThreads: Array<string | undefined> = [];
  const intakeSets: Array<TaskIntakeSetItem[] | undefined> = [];
  const resultCalls: string[] = [];
  const creates: TaskDraft[] = [];
  const pendingStarts: Array<() => void> = [];
  const pendingResults: Array<() => void> = [];
  const replies = options.replies ?? [options.reply ?? proposal];
  const client: TaskApi = {
    mode: options.mode ?? 'server',
    intakeTask(messages, conversationId, currentSet) {
      intakeCalls.push(messages.length);
      intakeThreads.push(conversationId);
      intakeSets.push(currentSet);
      return new Promise<TaskIntakeStart>((resolve) => pendingStarts.push(() => resolve(start)));
    },
    intakeResult(id) {
      resultCalls.push(id);
      if (options.resultFails) return Promise.reject(new Error('the intake agent failed: boom'));
      const reply = replies.shift() ?? proposal;
      return new Promise<TaskIntakeReply>((resolve) => pendingResults.push(() => resolve(reply)));
    },
    createTask(input) {
      creates.push(input);
      if (options.createFailsOn === creates.length) return Promise.reject(new Error('disk full'));
      return Promise.resolve(taskFor(input, `local:${creates.length}`));
    },
  };
  return {
    client,
    intakeCalls,
    intakeThreads,
    intakeSets,
    resultCalls,
    creates,
    resolveStart: () => pendingStarts.shift()?.(),
    resolveResult: () => pendingResults.shift()?.(),
  };
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

/** Sends, starts the durable run, settles it, then returns the parsed reply. */
async function completeIntake(api: ReturnType<typeof fakeApi>, runner: ReturnType<typeof createComposerRunner>) {
  runner.send();
  api.resolveStart();
  await flush();
  runner.intakeSettled(settled());
  api.resolveResult();
  await flush();
}

describe('createComposerRunner', () => {
  it('refuses a second send in the same tick: one intake call only', () => {
    const { client, intakeCalls } = fakeApi();
    const runner = createComposerRunner(client, () => undefined);
    runner.setInput('Export CSV');
    runner.send();
    runner.setInput('again');
    runner.send();
    expect(intakeCalls).toEqual([1]);
  });

  it('shows the pending turn without treating partial text as a draft', async () => {
    const api = fakeApi();
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export CSV');
    runner.send();
    api.resolveStart();
    await flush();
    runner.intakeProgress(streaming);
    expect(runner.getState()).toMatchObject({
      phase: 'asking', conversationId: start.conversationId, draft: null, progress: streaming,
    });

    runner.intakeSettled(settled());
    api.resolveResult();
    await flush();
    expect(runner.getState()).toMatchObject({ phase: 'proposed', conversationId: null, progress: [] });
    expect(api.resultCalls).toEqual([start.conversationId]);
  });

  it('runs a proposal to a created task and calls onCreated', async () => {
    const api = fakeApi();
    let created = 0;
    const runner = createComposerRunner(api.client, () => (created += 1));
    runner.setInput('Export CSV');
    await completeIntake(api, runner);
    expect(runner.getState().phase).toBe('proposed');

    runner.create();
    await flush();
    expect(api.creates[0]).toMatchObject({ title: 'Export CSV', source: 'auto' });
    expect(runner.getState()).toMatchObject({ phase: 'idle', draft: null });
    expect(runner.getState().notice?.key).toBe('local:1');
    expect(created).toBe(1);
  });

  it('a follow-up continues the conversation the first message started', async () => {
    const api = fakeApi();
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export CSV');
    await completeIntake(api, runner);
    expect(runner.getState().thread).toBe(start.conversationId);

    runner.setInput('Only the board');
    runner.send();
    api.resolveStart();
    await flush();
    expect(api.intakeThreads).toEqual([undefined, start.conversationId]);
    expect(api.intakeCalls).toEqual([1, 3]);
  });

  it('answers contract questions in the same conversation and settles the follow-up', async () => {
    const api = fakeApi({ replies: [questionReply, proposal] });
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export CSV');
    await completeIntake(api, runner);
    expect(runner.getState().questions).toEqual(questionReply.questions);

    runner.answerQuestions('Answers:\nScreen: Task board');
    api.resolveStart();
    await flush();
    expect(api.intakeThreads).toEqual([undefined, start.conversationId]);
    expect(api.intakeCalls).toEqual([1, 3]);
    expect(runner.getState().messages.at(-1)).toEqual({ role: 'user', content: 'Answers:\nScreen: Task board' });

    runner.intakeSettled(settled());
    api.resolveResult();
    await flush();
    expect(runner.getState()).toMatchObject({ phase: 'proposed', questions: [], draft });
  });

  it('a new issue after Create starts a new conversation', async () => {
    const api = fakeApi();
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export CSV');
    await completeIntake(api, runner);
    runner.create();
    await flush();
    expect(runner.getState().thread).toBeNull();

    runner.setInput('Next issue');
    runner.send();
    expect(api.intakeThreads).toEqual([undefined, undefined]);
  });

  it('a reply that arrives after Discard does not bring the draft back', async () => {
    const api = fakeApi();
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export CSV');
    runner.send();
    api.resolveStart();
    await flush();
    runner.discard();
    runner.intakeSettled(settled());
    api.resolveResult();
    await flush();
    expect(runner.getState()).toMatchObject({ draft: null, phase: 'idle', messages: [], progress: [] });
  });

  it('reports a sub-task failure and calls onCreated, without keeping a retryable draft', async () => {
    const api = fakeApi({ createFailsOn: 2 });
    let created = 0;
    const runner = createComposerRunner(api.client, () => (created += 1));
    runner.setInput('Export CSV');
    await completeIntake(api, runner);
    runner.create();
    await flush();
    expect(runner.getState()).toMatchObject({ draft: null, phase: 'idle' });
    expect(runner.getState().error).toBe('Created local:1, but a sub-task failed: disk full');
    expect(created).toBe(1);
  });

  it('restores the typed message and shows no draft when the settled run failed', async () => {
    const api = fakeApi({ resultFails: true });
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('  Export CSV  ');
    runner.send();
    api.resolveStart();
    await flush();
    runner.intakeProgress(streaming);
    runner.intakeSettled(settled());
    await flush();
    expect(runner.getState()).toMatchObject({
      input: 'Export CSV', messages: [], draft: null, phase: 'idle', progress: [], conversationId: null,
    });
    expect(runner.getState().error).toBe('the intake agent failed: boom');
  });

  it('is offline in mock mode and never calls the intake', () => {
    const { client, intakeCalls } = fakeApi({ mode: 'mock' });
    const runner = createComposerRunner(client, () => undefined);
    runner.setInput('Export CSV');
    runner.send();
    expect(runner.offline).toBe(true);
    expect(intakeCalls).toHaveLength(0);
  });
});

const setReply: TaskIntakeReply = {
  reply: 'Two linked issues.',
  draft: null,
  set: [
    { ref: 'c', title: 'CSV button', body: '', parent: 'p', related: [] },
    { ref: 'p', title: 'Export', body: 'Context', parent: null, related: [] },
  ],
  questions: null,
};

describe('createComposerRunner: a proposed set (#99)', () => {
  it('shows the set as the proposal, with no single draft', async () => {
    const api = fakeApi({ reply: setReply });
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export with a CSV button');
    await completeIntake(api, runner);
    expect(runner.getState()).toMatchObject({ phase: 'proposed', draft: null });
    expect(runner.getState().set.map((item) => item.ref)).toEqual(['c', 'p']);
  });

  it('creates the set on confirm: parents first, children attached to the new parent key', async () => {
    const api = fakeApi({ reply: setReply });
    let created = 0;
    const runner = createComposerRunner(api.client, () => (created += 1));
    runner.setInput('Export with a CSV button');
    await completeIntake(api, runner);

    runner.create();
    await flush();
    expect(api.creates.map((input) => input.title)).toEqual(['Export', 'CSV button']);
    expect(api.creates[1]).toMatchObject({ source: 'local', parent: 'local:1' });
    expect(runner.getState()).toMatchObject({ phase: 'idle', set: [], draft: null });
    expect(runner.getState().notice).toEqual({ text: 'Created 2 issues in the local board.', key: 'local:1' });
    expect(created).toBe(1);
  });

  it('a set that failed before anything was created stays proposed, so the user can retry', async () => {
    const api = fakeApi({ reply: setReply, createFailsOn: 1 });
    let created = 0;
    const runner = createComposerRunner(api.client, () => (created += 1));
    runner.setInput('Export with a CSV button');
    await completeIntake(api, runner);

    runner.create();
    await flush();
    expect(runner.getState()).toMatchObject({ phase: 'proposed' });
    expect(runner.getState().set).toHaveLength(2);
    expect(created).toBe(0);
  });

  it('a partly created set is dropped, names the failure, and refreshes the Board', async () => {
    const api = fakeApi({ reply: setReply, createFailsOn: 2 });
    let created = 0;
    const runner = createComposerRunner(api.client, () => (created += 1));
    runner.setInput('Export with a CSV button');
    await completeIntake(api, runner);

    runner.create();
    await flush();
    expect(runner.getState()).toMatchObject({ phase: 'idle', set: [], draft: null });
    expect(runner.getState().error).toContain('Created 1 of the set');
    expect(runner.getState().error).toContain('CSV button');
    expect(created).toBe(1);
  });

  it('sends the set the user is reviewing with the next message, so the agent can edit it', async () => {
    const api = fakeApi({ reply: setReply });
    const runner = createComposerRunner(api.client, () => undefined);
    runner.setInput('Export with a CSV button');
    await completeIntake(api, runner);

    runner.setInput('Drop the CSV button');
    runner.send();
    api.resolveStart();
    await flush();
    expect(api.intakeSets[1]).toEqual(setReply.set);
  });
});
