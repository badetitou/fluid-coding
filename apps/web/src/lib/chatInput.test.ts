import { describe, expect, it } from 'vitest';
import { clearSentText } from './chatInput';

describe('clearSentText', () => {
  it('empties the field when it still holds the sent message', () => {
    expect(clearSentText('Fix the build', 'Fix the build')).toBe('');
    expect(clearSentText('Fix the build\n', 'Fix the build')).toBe('');
  });

  it('keeps text typed while the send was in progress', () => {
    expect(clearSentText('Fix the build and the tests', 'Fix the build')).toBe('Fix the build and the tests');
    expect(clearSentText('Something else', 'Fix the build')).toBe('Something else');
  });
});
