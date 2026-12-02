import { describe, expect, it } from 'vitest';
import { contextFill, formatTokens } from './contextModel';

describe('contextFill', () => {
  it('shows nothing until the agent has reported a window', () => {
    expect(contextFill(undefined)).toBeNull();
    expect(contextFill(null)).toBeNull();
    expect(contextFill({ used: 0, size: 0 })).toBeNull();
  });

  it('turns the reported tokens into a ratio, a percent and a label', () => {
    expect(contextFill({ used: 50_000, size: 200_000 })).toEqual({
      ratio: 0.25,
      percent: 25,
      label: '50k of 200k tokens in context (25%)',
    });
  });

  it('never goes past a full ring', () => {
    expect(contextFill({ used: 300_000, size: 200_000 })?.ratio).toBe(1);
  });
});

describe('formatTokens', () => {
  it('keeps small counts exact and shortens the rest', () => {
    expect(formatTokens(950)).toBe('950');
    expect(formatTokens(12_400)).toBe('12k');
    expect(formatTokens(1_000_000)).toBe('1M');
    expect(formatTokens(1_200_000)).toBe('1.2M');
  });
});
