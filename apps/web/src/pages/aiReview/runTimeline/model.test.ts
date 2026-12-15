import { describe, expect, it } from 'vitest';
import type { CatDataset } from '@fluid-coding/contracts';
import { MAX_IDLE_POLLS, nextIdle, pollDelay, sameDataset } from './model';

const base = { v: 2, t0: 1, kinds: [], projects: ['p'], calls: [1, 2] } as unknown as CatDataset;

describe('timeline polling model', () => {
  it('polls every second while changing and every 3 s once idle', () => {
    expect(pollDelay(0)).toBe(1000);
    expect(pollDelay(MAX_IDLE_POLLS - 1)).toBe(1000);
    expect(pollDelay(MAX_IDLE_POLLS)).toBe(3000);
  });

  it('ignores the built stamp', () => {
    expect(sameDataset({ ...base, built: 'a' }, { ...base, built: 'b' })).toBe(true);
    expect(sameDataset({ ...base, built: 'a' }, { ...base })).toBe(true);
  });

  it('sees a changed row', () => {
    expect(sameDataset(base, { ...base, calls: [1, 3] })).toBe(false);
  });

  it('counts idle polls and resets on change', () => {
    expect(nextIdle(0, null, base)).toBe(0);
    expect(nextIdle(2, base, { ...base, built: 'x' })).toBe(3);
    expect(nextIdle(2, base, { ...base, calls: [] })).toBe(0);
  });
});
