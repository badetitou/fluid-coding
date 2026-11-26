import { describe, expect, it } from 'vitest';
import { groupByTask } from './reviewGroups';

interface Item {
  id: string;
  taskKey: string;
}

describe('groupByTask', () => {
  it('returns no groups for no items', () => {
    expect(groupByTask<Item>([])).toEqual([]);
  });

  it('groups items by task key, keeping first-seen group order and item order', () => {
    const groups = groupByTask<Item>([
      { id: 'a', taskKey: 'local:2' },
      { id: 'b', taskKey: 'local:1' },
      { id: 'c', taskKey: 'local:2' },
      { id: 'd', taskKey: 'local:3' },
      { id: 'e', taskKey: 'local:1' },
    ]);
    expect(groups.map((group) => group.taskKey)).toEqual(['local:2', 'local:1', 'local:3']);
    expect(groups.map((group) => group.items.map((item) => item.id))).toEqual([
      ['a', 'c'],
      ['b', 'e'],
      ['d'],
    ]);
  });

  it('does not mutate the input array', () => {
    const items: Item[] = [
      { id: 'a', taskKey: 'local:1' },
      { id: 'b', taskKey: 'local:1' },
    ];
    groupByTask(items);
    expect(items).toHaveLength(2);
  });
});
