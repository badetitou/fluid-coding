import { describe, expect, it } from 'vitest';
import { applyOps, parseProgress, type ReviewProgress } from './reviewProgress';

const base: ReviewProgress = {
  revision: 3,
  recovered: false,
  files: [
    { path: 'a', status: 'unviewed', kind: null, markedAt: null, headAtMark: null },
    { path: 'b', status: 'changed', kind: 'viewed', markedAt: 't', headAtMark: 'h' },
  ],
};

describe('applyOps', () => {
  it('marks, clears and bumps the revision once per batch', () => {
    const next = applyOps(base, [{ op: 'mark', path: 'a', kind: 'skimmed' }, { op: 'clear', path: 'b' }], 'now');
    expect(next.revision).toBe(4);
    expect(next.files[0]).toMatchObject({ status: 'skimmed', kind: 'skimmed', markedAt: 'now' });
    expect(next.files[1]).toMatchObject({ status: 'unviewed', kind: null, markedAt: null });
  });

  it('is a no-op for an empty batch', () => {
    expect(applyOps(base, [])).toBe(base);
  });
});

describe('parseProgress', () => {
  it('accepts the ADR body and ignores extra fields', () => {
    const parsed = parseProgress({
      revision: 7,
      recovered: true,
      totals: {},
      files: [{ path: 'x', status: 'changed', kind: 'viewed', hash: 'h', markedAt: 't', headAtMark: 'c' }],
    });
    expect(parsed.recovered).toBe(true);
    expect(parsed.files[0]?.status).toBe('changed');
  });

  it('rejects a body that is not the contract', () => {
    expect(() => parseProgress(null)).toThrow();
    expect(() => parseProgress({ revision: 1, files: [{ path: 'x', status: 'seen' }] })).toThrow();
  });
});
