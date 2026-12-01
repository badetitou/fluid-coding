import { describe, expect, it } from 'vitest';
import { historyBeamRuns } from './historyModel';

describe('historyBeamRuns', () => {
  it('beams the active conversation while its turn runs', () => {
    expect(historyBeamRuns('a', 'a', true)).toBe(true);
  });

  it('stops once the turn settles', () => {
    expect(historyBeamRuns('a', 'a', false)).toBe(false);
  });

  it('never beams a conversation that is not active', () => {
    expect(historyBeamRuns('b', 'a', true)).toBe(false);
    expect(historyBeamRuns('a', null, true)).toBe(false);
  });
});
