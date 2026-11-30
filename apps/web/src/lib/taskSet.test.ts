import { describe, expect, it } from 'vitest';
import type { TaskIntakeSetItem } from '@fluid-coding/contracts';
import { firstLine, setCreationOrder, setIssueBody, setRows, setSummary } from './taskSet';

const item = (ref: string, parent: string | null = null, related: string[] = [], body = ''): TaskIntakeSetItem => ({
  ref, title: `Issue ${ref}`, body, parent, related,
});

describe('setCreationOrder', () => {
  it('puts each parent before its children, otherwise keeps the agent order', () => {
    const ordered = setCreationOrder([item('c', 'p'), item('x'), item('p')]);
    expect(ordered.map((entry) => entry.ref)).toEqual(['p', 'c', 'x']);
  });

  it('throws on a missing parent or a cycle', () => {
    expect(() => setCreationOrder([item('c', 'ghost')])).toThrow('not in the set');
    expect(() => setCreationOrder([item('a', 'b'), item('b', 'a')])).toThrow('loops');
  });
});

describe('setRows', () => {
  it('nests children under their parent and keeps every item', () => {
    const rows = setRows([item('c1', 'p'), item('p'), item('x'), item('c2', 'p')]);
    expect(rows.map((row) => [row.item.ref, row.depth])).toEqual([['p', 0], ['c1', 1], ['c2', 1], ['x', 0]]);
  });

  it('shows an item whose parent is not in the set at the top level', () => {
    expect(setRows([item('a', 'ghost')]).map((row) => row.depth)).toEqual([0]);
  });
});

describe('setIssueBody and summaries', () => {
  it('lists related titles under a Related issues heading', () => {
    const titles = new Map([['p', 'Export'], ['d', 'Docs']]);
    expect(setIssueBody(item('a', null, ['p', 'd'], 'Context'), titles)).toBe(
      'Context\n\n## Related issues\n- Export\n- Docs\n',
    );
    expect(setIssueBody(item('a', null, [], 'Context'), titles)).toBe('Context');
    expect(setIssueBody(item('a', null, ['p']), titles)).toBe('## Related issues\n- Export\n');
  });

  it('summarises the counts in words', () => {
    expect(setSummary([item('p'), item('c', 'p')])).toBe('2 issues · 1 child issue');
    expect(setSummary([item('a', null, ['b']), item('b', null, ['a'])])).toBe('2 issues · 2 linked');
    expect(setSummary([item('p')])).toBe('1 issue');
  });

  it('takes the first non-empty line of a body', () => {
    expect(firstLine('\n  \nContext here\nmore')).toBe('Context here');
    expect(firstLine('  ')).toBe('');
  });
});
