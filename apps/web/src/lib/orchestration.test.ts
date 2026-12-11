import { describe, expect, it } from 'vitest';
import type { Task } from '@fluid-coding/contracts';
import { orchestrationError, orchestrationLabel, orchestrationOf, saveOrchestration, toggledOrchestration, withNesting } from './orchestration';

describe('orchestration', () => {
  it('keeps the sub-task fields of the board copy when a patch answers', () => {
    const board = {
      key: 'local:1',
      orchestration: 'off',
      childItems: [{ key: 'local:2', title: 'Step', status: 'todo' }],
      childCounts: { total: 1, done: 0, inProgress: 0 },
    } as unknown as Task;
    const patched = { key: 'local:1', orchestration: 'stacked' } as unknown as Task;
    const merged = withNesting(patched, board);
    expect(merged.orchestration).toBe('stacked');
    expect(merged.childItems).toEqual(board.childItems);
    expect(merged.childCounts).toEqual(board.childCounts);
  });

  it('treats absent as off', () => {
    expect(orchestrationOf(undefined)).toBe('off');
    expect(toggledOrchestration(undefined)).toBe('stacked');
  });
  it('toggles between stacked and off', () => {
    expect(toggledOrchestration('stacked')).toBe('off');
    expect(toggledOrchestration('off')).toBe('stacked');
  });
  it('labels the setting', () => {
    expect(orchestrationLabel('stacked')).toBe('Run sub-tasks one by one');
    expect(orchestrationLabel(undefined)).toContain('off');
  });
  it('names a failure', () => {
    expect(orchestrationError(new Error('boom'))).toBe('Could not save: boom');
    expect(orchestrationError('x')).toBe('Could not save: unknown error');
  });
  it('returns the failure message of a save, or null', async () => {
    expect(await saveOrchestration(() => Promise.resolve())).toBeNull();
    expect(await saveOrchestration(() => Promise.reject(new Error('offline')))).toBe('Could not save: offline');
  });
});
