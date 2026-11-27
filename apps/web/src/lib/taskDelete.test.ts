import type { Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { deleteConfirmation, resolveDelete } from './taskDelete';

function task(overrides: Partial<Task>): Task {
  return {
    version: 1,
    key: 'local:1',
    source: 'local',
    number: 1,
    title: 'A task',
    body: '',
    status: 'todo',
    children: [],
    labels: [],
    assignees: [],
    autowork: false,
    createdAt: '2026-11-26T10:00:00Z',
    updatedAt: '2026-11-26T10:00:00Z',
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
    ...overrides,
  };
}

describe('task deletion', () => {
  it('explains archiving for local tasks and closing for forge issues', () => {
    expect(deleteConfirmation(task({})).message).toContain('archived');
    const github = deleteConfirmation(task({ key: 'github:o/r#2', source: 'github' }));
    expect(github.message).toContain('closed on GitHub');
    expect(github.confirmLabel).toBe('Close on GitHub');
    expect(deleteConfirmation(task({ source: 'gitlab' })).confirmLabel).toBe('Close on GitLab');
  });

  it('only deletes after an explicit confirmation; cancel changes nothing', () => {
    const pending = task({});
    expect(resolveDelete(pending, 'cancel')).toBeNull();
    expect(resolveDelete(null, 'confirm')).toBeNull();
    expect(resolveDelete(pending, 'confirm')).toBe('local:1');
  });
});
