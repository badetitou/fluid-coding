import { describe, expect, it } from 'vitest';
import { taskSchema, type Task, type TaskDraft } from '@fluid-coding/contracts';
import { SetCreationError, SubtaskCreationError, createTaskSet, createTaskWithSubtasks, type TaskCreator } from './taskCreation';

const draft: TaskDraft = { title: 'Export CSV', body: '## Context', source: 'auto', labels: [] };

function taskFor(input: TaskDraft, key: string): Task {
  const source = key.startsWith('local') ? 'local' : key.startsWith('gitlab') ? 'gitlab' : 'github';
  return taskSchema.parse({
    version: 1,
    key,
    source,
    title: input.title,
    body: input.body,
    parent: input.parent,
    labels: input.labels,
    createdAt: '2026-11-26T10:00:00Z',
    updatedAt: '2026-11-26T10:00:00Z',
  });
}

/** A fake creator that records every draft and can fail on a chosen call. */
function fakeCreator(options: { source?: 'local' | 'github'; failOnCall?: number } = {}) {
  const calls: TaskDraft[] = [];
  const creator: TaskCreator = {
    async createTask(input) {
      calls.push(input);
      if (options.failOnCall === calls.length) throw new Error('disk full');
      const key = options.source === 'github' ? `github:o/r#${calls.length}` : `local:${calls.length}`;
      return taskFor(input, key);
    },
  };
  return { creator, calls };
}

describe('createTaskWithSubtasks', () => {
  it('writes the sub-tasks as a checklist and creates them as children of a local issue', async () => {
    const { creator, calls } = fakeCreator();
    const created = await createTaskWithSubtasks(creator, draft, ['Parse rows', 'Add test']);

    expect(created.key).toBe('local:1');
    expect(calls[0]?.body).toBe('## Context\n\n## Sub-tasks\n- [ ] Parse rows\n- [ ] Add test\n');
    expect(calls.slice(1)).toEqual([
      { title: 'Parse rows', body: '', source: 'local', parent: 'local:1', labels: [] },
      { title: 'Add test', body: '', source: 'local', parent: 'local:1', labels: [] },
    ]);
  });

  it('keeps the checklist only for a forge issue, with no child tasks', async () => {
    const { creator, calls } = fakeCreator({ source: 'github' });
    const created = await createTaskWithSubtasks(creator, draft, ['Parse rows']);

    expect(created.source).toBe('github');
    expect(calls).toHaveLength(1);
    expect(calls[0]?.body).toContain('- [ ] Parse rows');
  });

  it('creates just the issue when there are no sub-tasks', async () => {
    const { creator, calls } = fakeCreator();
    await createTaskWithSubtasks(creator, draft);
    expect(calls).toEqual([{ ...draft, body: '## Context' }]);
  });

  it('reports the parent when a sub-task fails, so it is not created twice', async () => {
    const { creator } = fakeCreator({ failOnCall: 2 });
    const error = await createTaskWithSubtasks(creator, draft, ['Parse rows']).catch((cause: unknown) => cause);

    expect(error).toBeInstanceOf(SubtaskCreationError);
    expect((error as SubtaskCreationError).parent.key).toBe('local:1');
    expect((error as Error).message).toBe('Created local:1, but a sub-task failed: disk full');
  });

  it('lets a failure to create the parent through unchanged', async () => {
    const creator: TaskCreator = {
      createTask: () => Promise.reject(new Error('forge refused')),
    };
    await expect(createTaskWithSubtasks(creator, draft)).rejects.toThrow('forge refused');
  });
});

describe('createTaskSet (#99)', () => {
  const items = [
    { ref: 'c', title: 'CSV button', body: '', parent: 'p', related: [] },
    { ref: 'p', title: 'Export', body: 'Context', parent: null, related: [] },
    { ref: 'd', title: 'Docs', body: '', parent: null, related: ['p'] },
  ];

  it('creates parents first, attaches children to the new key, and lists related issues in the body', async () => {
    const { creator, calls } = fakeCreator();
    const created = await createTaskSet(creator, items);
    expect(created.map((task) => task.title)).toEqual(['Export', 'CSV button', 'Docs']);
    expect(calls[1]).toEqual({ title: 'CSV button', body: '', source: 'local', labels: [], parent: 'local:1' });
    expect(calls[2]?.body).toBe('## Related issues\n- Export\n');
    expect(calls[0]?.parent).toBeUndefined();
  });

  it('creates the roots on auto, so a set works when local tasks are disabled', async () => {
    const { creator, calls } = fakeCreator({ source: 'github' });
    await createTaskSet(creator, [{ ref: 'a', title: 'Solo', body: '', parent: null, related: [] }]);
    expect(calls).toEqual([{ title: 'Solo', body: '', source: 'auto', labels: [] }]);
  });

  it('links a child of a GitHub parent as a sub-issue of the same forge', async () => {
    const { creator, calls } = fakeCreator({ source: 'github' });
    const created = await createTaskSet(creator, [
      { ref: 'p', title: 'Export', body: '', parent: null, related: [] },
      { ref: 'c', title: 'CSV button', body: 'Do it', parent: 'p', related: [] },
    ]);
    expect(created.map((task) => task.source)).toEqual(['github', 'github']);
    expect(calls[1]).toEqual({
      title: 'CSV button',
      body: 'Do it',
      source: 'github',
      labels: [],
      parent: 'github:o/r#1',
    });
  });

  it('keeps naming a GitLab parent in the body, since GitLab has no sub-issue link yet', async () => {
    const creator: TaskCreator = {
      async createTask(input) {
        const key = input.title === 'Export' ? 'gitlab:g/p#1' : 'gitlab:g/p#2';
        return taskFor(input, key);
      },
    };
    const calls: TaskDraft[] = [];
    const recording: TaskCreator = {
      async createTask(input) {
        calls.push(input);
        return creator.createTask(input);
      },
    };
    await createTaskSet(recording, [
      { ref: 'p', title: 'Export', body: '', parent: null, related: [] },
      { ref: 'c', title: 'CSV button', body: 'Do it', parent: 'p', related: [] },
    ]);
    expect(calls[1]).toEqual({
      title: 'CSV button',
      body: 'Do it\n\n## Related issues\n- Export\n',
      source: 'auto',
      labels: [],
    });
  });

  it('reports the issues that exist when a later one fails, so the caller does not retry them', async () => {
    const { creator } = fakeCreator({ failOnCall: 2 });
    const error = await createTaskSet(creator, items).catch((cause: unknown) => cause);
    expect(error).toBeInstanceOf(SetCreationError);
    expect((error as SetCreationError).created.map((task) => task.key)).toEqual(['local:1']);
    expect((error as SetCreationError).message).toContain('"CSV button" failed: disk full');
  });

  it('refuses a parent chain that loops instead of creating it', async () => {
    const { creator, calls } = fakeCreator();
    const loop = [
      { ref: 'a', title: 'A', body: '', parent: 'b', related: [] },
      { ref: 'b', title: 'B', body: '', parent: 'a', related: [] },
    ];
    await expect(createTaskSet(creator, loop)).rejects.toThrow('loops');
    expect(calls).toEqual([]);
  });
});
