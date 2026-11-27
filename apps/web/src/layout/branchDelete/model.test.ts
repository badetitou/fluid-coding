import type { BranchDeletePreview } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { deleteDialogModel, needsConfirmation } from './model';

const clean: BranchDeletePreview = {
  branch: 'spike',
  worktreePath: null,
  uncommitted: [],
  uncommittedCount: 0,
  unmerged: [],
  unmergedCount: 0,
};

const busy: BranchDeletePreview = {
  branch: '7-work',
  worktreePath: '/repo/.fluid-coding/worktrees/local-7',
  uncommitted: ['b.txt', 'src/lib.rs'],
  uncommittedCount: 2,
  unmerged: ['0156a3b agent work'],
  unmergedCount: 1,
};

describe('needsConfirmation', () => {
  it('follows the General setting, which is on by default', () => {
    expect(needsConfirmation({ confirmBranchDelete: true })).toBe(true);
    expect(needsConfirmation({ confirmBranchDelete: false })).toBe(false);
  });
});

describe('deleteDialogModel', () => {
  it('always says the deletion is permanent and the remote is untouched', () => {
    for (const model of [
      deleteDialogModel('spike', null, null),
      deleteDialogModel('spike', clean, null),
      deleteDialogModel('spike', busy, null),
      deleteDialogModel('spike', null, 'git failed'),
    ]) {
      expect(model.warning).toContain('permanently');
      expect(model.warning).toContain('remote branch is not touched');
      expect(model.confirmLabel).toBe('Delete branch');
    }
  });

  it('shows the branch name in the title', () => {
    expect(deleteDialogModel('spike', clean, null).title).toBe('Delete “spike”?');
  });

  it('lists uncommitted changes and unmerged commits when there are some', () => {
    const model = deleteDialogModel('7-work', busy, null);
    expect(model.lists).toEqual([
      {
        heading: 'Uncommitted changes in the worktree (2)',
        items: ['b.txt', 'src/lib.rs'],
        hidden: 0,
      },
      {
        heading: 'Commits not merged into main (1)',
        items: ['0156a3b agent work'],
        hidden: 0,
      },
    ]);
    expect(model.note).toBeNull();
  });

  it('counts the entries left out of a long list', () => {
    const many = {
      ...busy,
      uncommitted: Array.from({ length: 20 }, (_, index) => `f${index}.txt`),
      uncommittedCount: 23,
    };
    const [changes] = deleteDialogModel('7-work', many, null).lists;
    expect(changes?.items).toHaveLength(20);
    expect(changes?.hidden).toBe(3);
  });

  it('reports a clean branch instead of empty lists', () => {
    const model = deleteDialogModel('spike', clean, null);
    expect(model.lists).toEqual([]);
    expect(model.note).toBe('No uncommitted changes and no unmerged commits.');
  });

  it('says the check is still running while the preview loads', () => {
    const model = deleteDialogModel('spike', null, null);
    expect(model.lists).toEqual([]);
    expect(model.note).toMatch(/^Checking/);
  });

  it('tells the user the check failed but keeps the confirm action', () => {
    const model = deleteDialogModel('spike', null, 'git failed: no base');
    expect(model.note).toBe(
      'Could not check uncommitted changes or unmerged commits: git failed: no base',
    );
    expect(model.confirmLabel).toBe('Delete branch');
  });
});
