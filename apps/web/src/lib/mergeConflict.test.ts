import { describe, expect, it } from 'vitest';
import { requestMergeConflictFix } from './mergeConflict';

describe('merge conflict fix request', () => {
  it('asks the server to fix the conflict of that task', async () => {
    const sent: string[] = [];
    const result = await requestMergeConflictFix(
      'local:7',
      async (key) => {
        sent.push(key);
      },
      new Set(),
    );
    expect(result).toEqual({ ok: true });
    expect(sent).toEqual(['local:7']);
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
