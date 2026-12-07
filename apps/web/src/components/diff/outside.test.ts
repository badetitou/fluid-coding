import { describe, expect, it } from 'vitest';
import type { DiffLine } from '../../mock/data';
import { outsideChips, type Anno } from './model';

const lines: DiffLine[] = [
  { kind: 'hunk', text: '@@ -10,2 +10,2 @@' },
  { kind: 'ctx', old: 10, new: 10, text: 'a' },
  { kind: 'del', old: 11, text: 'b' },
  { kind: 'add', new: 11, text: 'c' },
];
const chip = (line: number, side: Anno['side'] = 'new'): Anno => ({
  id: `c${side}${line}`,
  path: 'a.ts',
  side,
  line,
  kind: 'chip',
  label: 'chip',
  confidence: 'exact',
  approximate: false,
  source: 't',
});

describe('outsideChips', () => {
  it('lists the chips whose line is not in the diff, on their own side', () => {
    const found = outsideChips(lines, [chip(10), chip(11), chip(42), chip(11, 'old'), chip(12, 'old')]);
    expect(found.map((c) => c.id)).toEqual(['cnew42', 'cold12']);
  });

  it('lists nothing when every chip sits on a row', () => {
    expect(outsideChips(lines, [chip(10), chip(11, 'old')])).toEqual([]);
  });
});
