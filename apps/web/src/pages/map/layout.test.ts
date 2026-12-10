import { describe, expect, it } from 'vitest';
import { boxSize, layoutMap, passesBehind } from './layout';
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
const map = (nodes: MapNode[], edges: MapData['edges'] = []): MapData => ({
  mode: 'containment',
  nodes,
  edges,
  roots: [],
  changedRoots: [],
  capped: false,
});
const fixed = () => ({ w: 100, h: 30 });

describe('boxSize', () => {
  it('grows with the label, within a floor and a ceiling', () => {
    const small = boxSize(node('a'), false, false);
    const long = boxSize(node('a'.repeat(80)), false, false);
    expect(small.w).toBeLessThan(long.w);
    expect(long.w).toBeLessThanOrEqual(224);
    expect(small.w).toBeGreaterThanOrEqual(76);
  });

  it('makes a collapsed container taller than a leaf, and a tag node taller still', () => {
    const leaf = boxSize(node('a'), false, false).h;
    expect(boxSize(node('a', { expandable: true, size: 3 }), false, false).h).toBeGreaterThan(leaf);
    expect(boxSize(node('a', { size: 3 }), true, false).h).toBeGreaterThan(leaf);
  });
});

describe('layoutMap', () => {
  it('places only the boxes that hold no other box', () => {
    const placed = layoutMap(
      map([node('c', { size: 3 }), node('m', { parent: 'c' }), node('f', { parent: 'c' })]),
      fixed,
    );
    expect([...placed.keys()].sort()).toEqual(['f', 'm']);
  });

  it('is deterministic: the same answer draws the same boxes', () => {
    const answer = map(
      [node('a'), node('b'), node('c')],
      [
        { from: 'a', to: 'b', weight: 1 },
        { from: 'b', to: 'c', weight: 1 },
      ],
    );
    expect([...layoutMap(answer, fixed)]).toEqual([...layoutMap(answer, fixed)]);
  });

  it('puts a dependent above its dependency', () => {
    const placed = layoutMap(map([node('user'), node('lib')], [{ from: 'user', to: 'lib', weight: 4 }]), fixed);
    expect(placed.get('user')?.y).toBeLessThan(placed.get('lib')?.y ?? 0);
  });

  it('keeps the children of a container inside a grid without overlap', () => {
    const kids = ['a', 'b', 'c', 'd'].map((key) => node(key, { parent: 'p' }));
    const placed = layoutMap(map([node('p', { size: 5 }), ...kids]), fixed);
    const points = kids.map((kid) => placed.get(kid.key));
    const spots = new Set(points.map((point) => `${point?.x},${point?.y}`));
    expect(spots.size).toBe(4);
  });

  it('survives a cycle between top-level boxes', () => {
    const placed = layoutMap(
      map(
        [node('a'), node('b')],
        [
          { from: 'a', to: 'b', weight: 1 },
          { from: 'b', to: 'a', weight: 1 },
        ],
      ),
      fixed,
    );
    expect(placed.size).toBe(2);
  });

  it('wraps a long level into several lines', () => {
    const many = Array.from({ length: 12 }, (_, i) => node(`n${i}`));
    const ys = new Set([...layoutMap(map(many), fixed).values()].map((point) => point.y));
    expect(ys.size).toBeGreaterThan(1);
  });

  it('answers an empty map with nothing placed', () => {
    expect(layoutMap(map([]), fixed).size).toBe(0);
  });
});

describe('passesBehind', () => {
  const box = { key: 'mid', x1: 40, y1: -20, x2: 60, y2: 20 };

  it('flags an edge that runs through an unrelated box', () => {
    expect(passesBehind({ x: 0, y: 0 }, { x: 100, y: 0 }, [box], new Set(['a', 'b']))).toBe(true);
  });

  it('ignores a box that holds an end, and an edge that goes around', () => {
    expect(passesBehind({ x: 0, y: 0 }, { x: 100, y: 0 }, [box], new Set(['mid']))).toBe(false);
    expect(passesBehind({ x: 0, y: 50 }, { x: 100, y: 50 }, [box], new Set())).toBe(false);
  });
});
