import { describe, expect, it } from 'vitest';
import { drawMap } from './elements';
import type { MapData, MapNode } from './model';

const node = (key: string, extra: Partial<MapNode> = {}): MapNode => ({
  key,
  name: key,
  kind: 'module',
  tags: [],
  expandable: false,
  changed: false,
  changedCount: 0,
  size: 1,
  ...extra,
});
const map = (nodes: MapNode[], edges: MapData['edges'] = [], mode: MapData['mode'] = 'containment'): MapData => ({
  mode,
  nodes,
  edges,
  roots: [],
  changedRoots: [],
  capped: false,
});

describe('drawMap', () => {
  const answer = map(
    [
      node('crate:a', { size: 3, changed: true, changedCount: 1 }),
      node('f', { parent: 'crate:a', changed: true, changedCount: 1 }),
      node('g', { parent: 'crate:a' }),
      node('crate:b', { expandable: true, size: 5 }),
    ],
    [{ from: 'f', to: 'crate:b', weight: 8 }],
  );

  it('nests boxes through their parent and carries the server weight on the edge', () => {
    const { elements } = drawMap(answer, false, 'dark');
    const byId = new Map(elements.map((element) => [element.data.id, element]));
    expect(byId.get('f')?.data.parent).toBe('crate:a');
    expect(byId.get('f>crate:b')?.data.weight).toBe(8);
    expect(byId.get('f>crate:b')?.data.source).toBe('f');
  });

  it('marks a collapsed container dashed, an open one as a compound and a changed one only with changes on', () => {
    const off = drawMap(answer, false, 'dark').elements;
    const on = drawMap(answer, true, 'dark').elements;
    const classes = (list: typeof off, id: string) => list.find((e) => e.data.id === id)?.classes;
    expect(classes(off, 'crate:b')).toContain('exp');
    expect(classes(off, 'crate:a')).toContain('cmp');
    expect(classes(off, 'f')).not.toContain('chg');
    expect(classes(on, 'f')).toContain('chg');
    expect(classes(on, 'g')).not.toContain('chg');
  });

  it('positions only the boxes that hold no other box', () => {
    const { positions } = drawMap(answer, false, 'dark');
    expect([...positions.keys()].sort()).toEqual(['crate:b', 'f', 'g']);
  });

  it('colours a tag node by its tag in the scheme given', () => {
    const tags = map([node('tag:crate:a', { name: 'crate:a', kind: 'tag', size: 4 })], [], 'tag');
    const dark = drawMap(tags, false, 'dark').elements[0]?.data.color;
    const light = drawMap(tags, false, 'light').elements[0]?.data.color;
    expect(dark).toMatch(/^hsl\(/);
    expect(dark).not.toBe(light);
    expect(drawMap(tags, false, 'dark').elements[0]?.classes).toContain('tagn');
  });
});
