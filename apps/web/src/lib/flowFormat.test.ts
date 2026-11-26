import { describe, expect, it } from 'vitest';
import { clipExcerpt, edgePaint, formatDuration } from './flowFormat';

describe('flowFormat', () => {
  it('formats durations across units', () => {
    expect(formatDuration(420)).toBe('420 ms');
    expect(formatDuration(1500)).toBe('1.5 s');
    expect(formatDuration(125_000)).toBe('2m 5s');
  });
  it('clips long excerpts with an ellipsis', () => {
    expect(clipExcerpt('abc', 5)).toBe('abc');
    expect(clipExcerpt('abcdefgh', 5)).toBe('abcd…');
  });
  it('paints errors red and clamps intensity', () => {
    expect(edgePaint(5, 1).stroke).toBe('var(--red)');
    expect(edgePaint(5, 0).strokeWidth).toBe(4);
    expect(edgePaint(Number.NaN, 0).strokeWidth).toBe(1);
  });
});
