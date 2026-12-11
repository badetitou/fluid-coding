import { describe, expect, it } from 'vitest';
import { withShowAllNodes } from './useShowAllNodes';

describe('withShowAllNodes', () => {
  it('sets only Structure\'s flag and keeps the rest of the settings', () => {
    const settings = { structure: { showAllNodes: false } };
    expect(withShowAllNodes(settings, true)).toEqual({ structure: { showAllNodes: true } });
    expect(settings).toEqual({ structure: { showAllNodes: false } }); // the input is not mutated
  });
});
