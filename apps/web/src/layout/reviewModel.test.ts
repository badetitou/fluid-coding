import type { ReviewOption } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { groupReviewOptions } from './reviewModel';

const option = (branch: string, kind: ReviewOption['kind']): ReviewOption => ({
  branch,
  kind,
  path: kind === 'branch' ? null : `/repo/${branch}`,
  taskKey: kind === 'task' ? 'local:1' : null,
  ahead: kind === 'branch' ? null : 1,
  current: false,
  deleteBlocker: null,
});

const options = [
  option('main', 'main'),
  option('1-first-task', 'task'),
  option('scratch', 'worktree'),
  option('spike', 'branch'),
];

describe('groupReviewOptions', () => {
  it('splits the ordered options into the menu sections', () => {
    const groups = groupReviewOptions(options);
    expect(groups.main?.branch).toBe('main');
    expect(groups.tasks.map((item) => item.branch)).toEqual(['1-first-task']);
    expect(groups.worktrees.map((item) => item.branch)).toEqual(['scratch']);
    expect(groups.branches.map((item) => item.branch)).toEqual(['spike']);
  });

  it('has no main section when the server listed none', () => {
    expect(groupReviewOptions([]).main).toBeNull();
  });
});
