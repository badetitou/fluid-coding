import { describe, expect, it } from 'vitest';
import { isProcessing, nextPollDelay } from './modelProgressModel';

describe('model progress', () => {
  it('reports processing only while the Model is indexing', () => {
    expect(isProcessing('indexing')).toBe(true);
    expect(isProcessing('ready')).toBe(false);
    expect(isProcessing('failed')).toBe(false);
  });

  it('polls faster while indexing and slower otherwise', () => {
    expect(nextPollDelay('indexing')).toBeLessThan(nextPollDelay('ready'));
    expect(nextPollDelay(null)).toBe(nextPollDelay('ready'));
  });
});
