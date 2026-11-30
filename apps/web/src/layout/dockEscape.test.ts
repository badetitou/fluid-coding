import { describe, expect, it } from 'vitest';
import { shouldCloseDockOnEscape } from './dockEscape';

describe('shouldCloseDockOnEscape', () => {
  it('closes when Escape is pressed inside the dock and not yet handled', () => {
    expect(shouldCloseDockOnEscape('Escape', false, true)).toBe(true);
  });

  it('leaves an already handled Escape alone', () => {
    expect(shouldCloseDockOnEscape('Escape', true, true)).toBe(false);
  });

  it('ignores Escape pressed outside the dock', () => {
    expect(shouldCloseDockOnEscape('Escape', false, false)).toBe(false);
  });

  it('ignores other keys', () => {
    expect(shouldCloseDockOnEscape('Enter', false, true)).toBe(false);
  });
});
