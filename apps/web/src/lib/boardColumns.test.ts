import type { Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { dropStatusFor, placementSignature, placeTask, placeTasks } from './boardColumns';

const task = (key: string, status: Task['status'], number = 1) => ({ key, status, number }) as Task;

describe('placeTask', () => {
  it('puts a waiting or failed run in Needs you, whatever the status', () => {
    expect(placeTask({ status: 'in_progress' }, { state: 'waiting' })).toBe('needs_you');
    expect(placeTask({ status: 'todo' }, { state: 'failed' })).toBe('needs_you');
  });
  it('puts a running run in Running', () => {
    expect(placeTask({ status: 'in_progress' }, { state: 'running' })).toBe('running');
  });
  it('puts a finished run or an in-review task in Ready for review', () => {
    expect(placeTask({ status: 'in_review' })).toBe('ready');
    expect(placeTask({ status: 'in_progress' })).toBe('ready');
    expect(placeTask({ status: 'in_progress' }, { state: 'finished' })).toBe('ready');
    expect(placeTask({ status: 'todo' }, { state: 'finished' })).toBe('todo');
  });
  it('keeps todo without a run in Todo and done in Done', () => {
    expect(placeTask({ status: 'todo' })).toBe('todo');
    expect(placeTask({ status: 'done' }, { state: 'running' })).toBe('done');
  });
});

describe('placeTasks', () => {
  it('groups by column, sorts by number and drops archived tasks', () => {
    const board = placeTasks(
      [task('b', 'todo', 2), task('a', 'todo', 1), task('c', 'archived'), task('d', 'in_progress')],
      { d: { state: 'running', conversationId: 'x', agent: 'fluid', tail: '', tools: { total: 0, searches: 0, edits: 0 }, steps: [] } },
    );
    expect(board.todo.map((t) => t.key)).toEqual(['a', 'b']);
    expect(board.running.map((t) => t.key)).toEqual(['d']);
    expect(Object.values(board).flat()).toHaveLength(3);
  });
  it('changes its signature when a card moves column', () => {
    const before = placeTasks([task('a', 'in_progress')], {});
    const after = placeTasks([task('a', 'in_progress')], { a: { state: 'waiting', conversationId: 'x', agent: 'f', tail: '', tools: { total: 0, searches: 0, edits: 0 }, steps: [] } });
    expect(placementSignature(before)).not.toBe(placementSignature(after));
  });
});

describe('dropStatusFor', () => {
  it('maps the columns that run an action and leaves the others out', () => {
    expect(dropStatusFor('running')).toBe('in_progress');
    expect(dropStatusFor('ready')).toBe('in_review');
    expect(dropStatusFor('done')).toBe('done');
    expect(dropStatusFor('todo')).toBeNull();
    expect(dropStatusFor('needs_you')).toBeNull();
  });
});
