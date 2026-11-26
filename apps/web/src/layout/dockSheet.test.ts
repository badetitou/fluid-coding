import { describe, expect, it } from 'vitest';
import { initialDockOpen, isNarrowViewport, toggledSheet } from './dockSheet';

describe('dock sheet rules', () => {
  it('treats 900 px and below as narrow', () => {
    expect(isNarrowViewport(375)).toBe(true);
    expect(isNarrowViewport(900)).toBe(true);
    expect(isNarrowViewport(901)).toBe(false);
    expect(isNarrowViewport(Number.NaN)).toBe(false);
  });

  it('starts closed on narrow viewports and open on wide ones', () => {
    expect(initialDockOpen(375)).toBe(false);
    expect(initialDockOpen(1280)).toBe(true);
  });

  it('toggles between peek and full', () => {
    expect(toggledSheet('peek')).toBe('full');
    expect(toggledSheet('full')).toBe('peek');
  });
});
