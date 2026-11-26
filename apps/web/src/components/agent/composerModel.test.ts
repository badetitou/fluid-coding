import { describe, expect, it } from 'vitest';
import { shouldSendOnEnter } from './composerModel';

describe('composer keyboard', () => {
  it('sends on Enter only', () => {
    expect(shouldSendOnEnter('Enter', false, false)).toBe(true);
    expect(shouldSendOnEnter('Enter', true, false)).toBe(false);
    expect(shouldSendOnEnter('Enter', false, true)).toBe(false);
    expect(shouldSendOnEnter('a', false, false)).toBe(false);
  });
});
