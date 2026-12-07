import { reviewStateResponseSchema } from '@fluid-coding/contracts';
import { beforeEach, describe, expect, it } from 'vitest';
import { applyOps, reviewProgressApi, type ReviewProgress } from './reviewProgress';

const base: ReviewProgress = {
  version: 1,
  key: { project: 'p', repo: '.', base: 'main', branch: 'b' },
  revision: 3,
  recovered: false,
  totals: { files: 2, unviewed: 1, viewed: 0, skimmed: 0, changed: 1 },
  files: [
    { path: 'a', status: 'unviewed', kind: null, hash: 'h1', markedAt: null, headAtMark: null },
    { path: 'b', status: 'changed', kind: 'viewed', hash: 'h2', markedAt: 't', headAtMark: 'h' },
  ],
  orphans: [],
  rollups: null,
};

describe('applyOps', () => {
  it('marks, clears, recounts totals and bumps the revision once per batch', () => {
    const next = applyOps(base, [{ op: 'mark', path: 'a', kind: 'skimmed' }, { op: 'clear', path: 'b' }], 'now');
    expect(next.revision).toBe(4);
    expect(next.files[0]).toMatchObject({ status: 'skimmed', kind: 'skimmed', markedAt: 'now' });
    expect(next.files[1]).toMatchObject({ status: 'unviewed', kind: null, markedAt: null });
    expect(next.totals).toEqual({ files: 2, unviewed: 1, viewed: 0, skimmed: 1, changed: 0 });
  });

  it('is a no-op for an empty batch', () => {
    expect(applyOps(base, [])).toBe(base);
  });
});

describe('mock mode', () => {
  beforeEach(() => reviewProgressApi.resetMock());

  it('serves a body the contract accepts, and keeps it valid after a write', async () => {
    const seeded = await reviewProgressApi.get(['a', 'b', 'c', 'd']);
    expect(reviewStateResponseSchema.parse(seeded).totals).toMatchObject({ files: 4, viewed: 1, changed: 1, skimmed: 1, unviewed: 1 });
    const after = await reviewProgressApi.apply([{ op: 'mark', path: 'd', kind: 'viewed' }], seeded.revision);
    expect(reviewStateResponseSchema.parse(after).revision).toBe(seeded.revision + 1);
  });
});
