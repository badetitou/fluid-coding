import type { Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { archiveNotice, deleteConfirmation, resolveDelete } from './taskDelete';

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
    links: { changes: [], pullRequests: [] },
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

describe('archiveNotice', () => {
  const closed = task({ source: 'github', key: 'github:o/r#7' });

  it('names an archived local task and a closed forge issue', () => {
    expect(archiveNotice({ task: task({}), branchCleanup: null })).toBe('Archived local:1.');
    expect(archiveNotice({ task: closed, branchCleanup: null })).toBe(
      'Closed github:o/r#7 on github.',
    );
  });

  it('says a removed branch was cleaned up', () => {
    expect(
      archiveNotice({ task: closed, branchCleanup: { kind: 'removed', branch: '7-fix' } }),
    ).toBe('Closed github:o/r#7 on github. Removed the worktree and branch 7-fix.');
  });

  it('says why a branch was kept, with every reason', () => {
    expect(
      archiveNotice({
        task: closed,
        branchCleanup: {
          kind: 'kept',
          branch: '7-fix',
          reasons: [
            'the branch is not merged into the base branch',
            'its worktree has 2 uncommitted change(s)',
          ],
        },
      }),
    ).toBe(
      'Closed github:o/r#7 on github. Kept the branch 7-fix: the branch is not merged into the base branch; its worktree has 2 uncommitted change(s).',
    );
  });

  it('says a failed cleanup without blocking the close', () => {
    expect(
      archiveNotice({
        task: closed,
        branchCleanup: { kind: 'failed', branch: '7-fix', message: 'git failed: locked' },
      }),
    ).toBe(
      'Closed github:o/r#7 on github. Could not clean up the branch 7-fix: git failed: locked',
    );
  });
});

