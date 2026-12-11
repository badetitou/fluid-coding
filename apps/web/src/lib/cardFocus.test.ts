import { describe, expect, it } from 'vitest';
import { shouldRestoreFocus } from './cardFocus';

describe('shouldRestoreFocus', () => {
  it('restores when the focused control was removed and focus fell to the page', () => {
    expect(shouldRestoreFocus({ connected: false }, true)).toBe(true);
  });
  it('leaves focus alone when the control is still there, was never remembered, or focus moved on', () => {
    expect(shouldRestoreFocus({ connected: true }, true)).toBe(false);
    expect(shouldRestoreFocus(null, true)).toBe(false);
    expect(shouldRestoreFocus({ connected: false }, false)).toBe(false);
  });
});
