import { describe, expect, it } from 'vitest';
import { FIX_CONFLICT_REQUEST, requestMergeConflictFix, takesMergeConflictFix } from './mergeConflict';

describe('merge conflict fix button visibility', () => {
  it('is offered only for a task whose status is merge conflict', () => {
    expect(takesMergeConflictFix({ status: 'merge_conflict' })).toBe(true);
    for (const status of ['todo', 'in_progress', 'in_review', 'done', 'archived']) {
      expect(takesMergeConflictFix({ status })).toBe(false);
    }
  });
});

describe('merge conflict fix request', () => {
  it('posts the fix request to the task chat for that task', async () => {
    const sent: Array<[string, string]> = [];
    const result = await requestMergeConflictFix(
      'local:7',
      async (key, text) => {
        sent.push([key, text]);
      },
      new Set(),
    );
    expect(result).toEqual({ ok: true });
    expect(sent).toEqual([['local:7', FIX_CONFLICT_REQUEST]]);
    expect(FIX_CONFLICT_REQUEST).toContain('merge conflict');
  });

  it('refuses a second request for a task that already has one pending', async () => {
    const pending = new Set(['local:7']);
    let calls = 0;
    const result = await requestMergeConflictFix(
      'local:7',
      async () => {
        calls += 1;
      },
      pending,
    );
    expect(result.ok).toBe(false);
    expect(calls).toBe(0);
    expect(pending.has('local:7')).toBe(true);
  });

  it('reports a failed send with its reason and frees the task for another try', async () => {
    const pending = new Set<string>();
    const result = await requestMergeConflictFix(
      'local:7',
      async () => {
        throw new Error('the agent is not registered');
      },
      pending,
    );
    expect(result).toEqual({ ok: false, message: 'Fix request failed: the agent is not registered' });
    expect(pending.size).toBe(0);
  });

  it('gives a generic reason when the failure is not an Error', async () => {
    const result = await requestMergeConflictFix(
      'local:7',
      async () => {
        throw 'offline';
      },
      new Set(),
    );
    expect(result).toEqual({ ok: false, message: 'Fix request failed: the fix request could not be sent' });
  });
});
