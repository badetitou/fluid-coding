import type { Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { groupByStatus, nextStatus, openCount, sourceMark, taskStatuses } from './tasks';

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
    createdAt: '2026-11-25T10:00:00Z',
    updatedAt: '2026-11-25T10:00:00Z',
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
    ...overrides,
  };
}

describe('groupByStatus', () => {
  it('places every task in its status column and keeps all four columns', () => {
    const board = groupByStatus([
      task({ key: 'local:2', number: 2, status: 'todo' }),
      task({ key: 'local:3', number: 3, status: 'done' }),
      task({ key: 'local:4', number: 4, status: 'in_progress' }),
      task({ key: 'local:5', number: 5, status: 'in_review' }),
    ]);

    expect(Object.keys(board)).toEqual(taskStatuses);
    expect(board.todo.map((item) => item.key)).toEqual(['local:2']);
    expect(board.in_progress.map((item) => item.key)).toEqual(['local:4']);
    expect(board.in_review.map((item) => item.key)).toEqual(['local:5']);
    expect(board.done.map((item) => item.key)).toEqual(['local:3']);
  });

  it('sorts each column by task number, treating a missing number as zero', () => {
    const board = groupByStatus([
      task({ key: 'local:30', number: 30, status: 'todo' }),
      task({ key: 'local:10', number: 10, status: 'todo' }),
      task({ key: 'local:20', number: 20, status: 'todo' }),
      task({ key: 'local:without-number', number: undefined, status: 'todo' }),
    ]);

    expect(board.todo.map((item) => item.key)).toEqual([
      'local:without-number',
      'local:10',
      'local:20',
      'local:30',
    ]);
    expect(board.in_progress).toEqual([]);
  });
});

describe('sourceMark', () => {
  it('maps each source to its compact glyph', () => {
    expect(sourceMark('local')).toBe('⌂');
    expect(sourceMark('github')).toBe('◇');
    expect(sourceMark('gitlab')).toBe('◆');
  });
});

describe('openCount', () => {
  it('counts every task that is not done', () => {
    expect(
      openCount([
        task({ key: 'local:1', status: 'todo' }),
        task({ key: 'local:2', status: 'in_progress' }),
        task({ key: 'local:3', status: 'in_review' }),
        task({ key: 'local:4', status: 'done' }),
      ]),
    ).toBe(3);
  });

  it('returns zero for an empty board or a fully done board', () => {
    expect(openCount([])).toBe(0);
    expect(openCount([task({ status: 'done' })])).toBe(0);
  });
});

describe('nextStatus', () => {
  it('advances one column at a time', () => {
    expect(nextStatus('todo')).toBe('in_progress');
    expect(nextStatus('in_progress')).toBe('in_review');
    expect(nextStatus('in_review')).toBe('done');
  });

  it('keeps done tasks in the last column', () => {
    expect(nextStatus('done')).toBe('done');
    expect(taskStatuses.at(-1)).toBe(nextStatus(taskStatuses.at(-1) ?? 'todo'));
  });
});
