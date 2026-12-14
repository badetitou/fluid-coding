import { describe, expect, it } from 'vitest';
import { NOW_MIN_REFETCH_MS, shouldPoll, shouldRefetch } from './model';

const base = Date.parse('2026-11-25T10:00:00Z');

describe('shouldRefetch', () => {
  it('uses a 10 s throttle', () => {
    expect(NOW_MIN_REFETCH_MS).toBe(10_000);
  });

  it('fetches when nothing was fetched yet', () => {
    expect(shouldRefetch(null, base, false)).toBe(true);
  });

  it('is throttled below 10 s', () => {
    expect(shouldRefetch(base, base + 9_999, false)).toBe(false);
    expect(shouldRefetch(base, base, false)).toBe(false);
  });

  it('allows a refetch at exactly 10 s', () => {
    expect(shouldRefetch(base, base + 10_000, false)).toBe(true);
  });

  it('lets a forced (user Retry) refetch run immediately', () => {
    expect(shouldRefetch(base, base + 1, true)).toBe(true);
    expect(shouldRefetch(null, base, true)).toBe(true);
  });
});

describe('shouldPoll', () => {
  it('polls only while the tab is visible', () => {
    expect(shouldPoll('visible')).toBe(true);
    expect(shouldPoll('hidden')).toBe(false);
  });
});
