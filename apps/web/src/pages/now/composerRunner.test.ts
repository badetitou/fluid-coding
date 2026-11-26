import { describe, expect, it } from 'vitest';
import type { Task, TaskDraft, TaskIntakeDraft, TaskIntakeReply } from '@fluid-coding/contracts';
import { taskSchema } from '@fluid-coding/contracts';
import { createComposerRunner, type TaskApi } from './composerRunner';

const draft: TaskIntakeDraft = { title: 'Export CSV', body: '## Context', subtasks: ['Parse'] };
const proposal: TaskIntakeReply = { reply: 'Draft ready.', draft };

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

/** A fake API whose intake and creation resolve when the test says so. */
function fakeApi(options: { mode?: 'server' | 'mock'; createFailsOn?: number } = {}) {
  const intakeCalls: number[] = [];
  const creates: TaskDraft[] = [];
  const pending: Array<() => void> = [];
  const client: TaskApi = {
    mode: options.mode ?? 'server',
    intakeTask(messages) {
      intakeCalls.push(messages.length);
      return new Promise<TaskIntakeReply>((resolve) => pending.push(() => resolve(proposal)));
    },
    createTask(input) {
      creates.push(input);
      if (options.createFailsOn === creates.length) return Promise.reject(new Error('disk full'));
      return Promise.resolve(taskFor(input, `local:${creates.length}`));
    },
  };
  return { client, intakeCalls, creates, resolveNext: () => pending.shift()?.() };
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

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

  it('runs a proposal to a created task and calls onCreated', async () => {
    const { client, creates, resolveNext } = fakeApi();
    let created = 0;
    const runner = createComposerRunner(client, () => (created += 1));
    runner.setInput('Export CSV');
    runner.send();
    resolveNext();
    await flush();
    expect(runner.getState().phase).toBe('proposed');

    runner.create();
    await flush();
    expect(creates[0]).toMatchObject({ title: 'Export CSV', source: 'auto' });
    expect(runner.getState()).toMatchObject({ phase: 'idle', draft: null });
    expect(runner.getState().notice?.key).toBe('local:1');
    expect(created).toBe(1);
  });

  it('a reply that arrives after Discard does not bring the draft back', async () => {
    const { client, resolveNext } = fakeApi();
    const runner = createComposerRunner(client, () => undefined);
    runner.setInput('Export CSV');
    runner.send();
    runner.discard();
    resolveNext();
    await flush();
    expect(runner.getState()).toMatchObject({ draft: null, phase: 'idle', messages: [] });
  });

  it('reports a sub-task failure and calls onCreated, without keeping a retryable draft', async () => {
    const { client, resolveNext } = fakeApi({ createFailsOn: 2 });
    let created = 0;
    const runner = createComposerRunner(client, () => (created += 1));
    runner.setInput('Export CSV');
    runner.send();
    resolveNext();
    await flush();
    runner.create();
    await flush();
    expect(runner.getState()).toMatchObject({ draft: null, phase: 'idle' });
    expect(runner.getState().error).toBe('Created local:1, but a sub-task failed: disk full');
    expect(created).toBe(1);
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
