import { describe, expect, it } from 'vitest';
import type { CatDataset } from '@fluid-coding/contracts';
import { datasetKey, sameDataset } from './model';

const base = { v: 2, t0: 1, kinds: [], projects: ['p'], calls: [1, 2] } as unknown as CatDataset;

describe('timeline polling model', () => {
  it('ignores the built stamp', () => {
    expect(sameDataset({ ...base, built: 'a' }, { ...base, built: 'b' })).toBe(true);
    expect(sameDataset({ ...base, built: 'a' }, { ...base })).toBe(true);
  });

  it('sees a changed row', () => {
    expect(sameDataset(base, { ...base, calls: [1, 3] })).toBe(false);
  });

  it('keys the content only, whatever built says', () => {
    expect(datasetKey({ ...base, built: 'a' })).toBe(datasetKey({ ...base, built: 'b' }));
    expect(datasetKey(base)).not.toBe(datasetKey({ ...base, calls: [] }));
  });
});
