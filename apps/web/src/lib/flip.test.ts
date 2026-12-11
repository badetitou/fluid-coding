import { describe, expect, it } from 'vitest';
import { enteringKeys, flipDeltas } from './flip';

const at = (x: number, y: number) => ({ x, y });

describe('flipDeltas', () => {
  it('returns the inverse move of the cards that moved', () => {
    const before = new Map([['a', at(0, 0)], ['b', at(10, 10)]]);
    const after = new Map([['a', at(100, 20)], ['b', at(10, 10.4)]]);
    expect([...flipDeltas(before, after)]).toEqual([['a', at(-100, -20)]]);
  });
  it('ignores a card with no previous position', () => {
    expect(flipDeltas(new Map(), new Map([['a', at(1, 1)]])).size).toBe(0);
  });
});

describe('enteringKeys', () => {
  it('lists new cards, but not on the first layout', () => {
    expect(enteringKeys(new Map(), new Map([['a', at(0, 0)]]))).toEqual([]);
    expect(enteringKeys(new Map([['a', at(0, 0)]]), new Map([['a', at(0, 0)], ['b', at(0, 0)]]))).toEqual(['b']);
  });
});
