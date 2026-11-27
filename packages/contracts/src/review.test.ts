import { describe, expect, it } from 'vitest';
import { reviewStateSchema } from './review';

const task = {
  branch: '1-first-task',
  kind: 'task',
  path: '/repo/.fluid-coding/worktrees/local-1',
  taskKey: 'local:1',
  ahead: 1,
  current: true,
} as const;

describe('review state contract', () => {
  it('parses an active review with its options', () => {
    const state = reviewStateSchema.parse({
      active: { branch: '1-first-task', path: task.path, base: 'main', taskKey: 'local:1' },
      options: [
        { branch: 'main', kind: 'main', path: '/repo', taskKey: null, ahead: 0, current: false },
        task,
        { branch: 'spike', kind: 'branch', path: null, taskKey: null, ahead: null, current: false },
      ],
    });
    expect(state.options).toHaveLength(3);
    expect(state.active?.taskKey).toBe('local:1');
  });

  it('accepts no active review on the main checkout', () => {
    expect(reviewStateSchema.parse({ active: null, options: [] }).active).toBeNull();
  });

  it('rejects an unknown option kind', () => {
    expect(
      reviewStateSchema.safeParse({
        active: null,
        options: [{ ...task, kind: 'remote' }],
      }).success,
    ).toBe(false);
  });
});
