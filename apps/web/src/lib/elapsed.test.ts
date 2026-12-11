import { describe, expect, it } from 'vitest';
import { elapsedSince, formatElapsed } from './elapsed';

describe('formatElapsed', () => {
  it('formats seconds, minutes and hours', () => {
    expect(formatElapsed(12_900)).toBe('12s');
    expect(formatElapsed(341_000)).toBe('5m 41s');
    expect(formatElapsed(3_720_000)).toBe('1h 02m');
  });
  it('reads bad input as zero', () => {
    expect(formatElapsed(-5)).toBe('0s');
    expect(formatElapsed(Number.NaN)).toBe('0s');
  });
});

describe('elapsedSince', () => {
  it('counts from the start and ignores a missing or invalid one', () => {
    expect(elapsedSince('2026-12-01T10:00:00Z', Date.parse('2026-12-01T10:00:05Z'))).toBe(5000);
    expect(elapsedSince(undefined, 1)).toBeNull();
    expect(elapsedSince('nope', 1)).toBeNull();
  });
});
