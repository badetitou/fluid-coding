import { describe, expect, it } from 'vitest';
import { relativeAge } from './relativeAge';

const now = Date.parse('2026-12-01T12:00:00Z');
const ago = (ms: number) => new Date(now - ms).toISOString();

describe('relativeAge', () => {
  it('reads a fresh or future time as now', () => {
    expect(relativeAge(now, ago(0))).toBe('now');
    expect(relativeAge(now, ago(9_000))).toBe('now');
    expect(relativeAge(now, ago(-30_000))).toBe('now');
  });
  it('steps through seconds, minutes, hours and days', () => {
    expect(relativeAge(now, ago(42_000))).toBe('42s ago');
    expect(relativeAge(now, ago(125_000))).toBe('2m ago');
    expect(relativeAge(now, ago(3 * 3_600_000))).toBe('3h ago');
    expect(relativeAge(now, ago(49 * 3_600_000))).toBe('2d ago');
  });
  it('is empty for an unreadable time', () => {
    expect(relativeAge(now, 'soon')).toBe('');
  });
});
