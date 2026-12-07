import { describe, expect, it } from 'vitest';
import {
  boxAt,
  cellTitle,
  fitRect,
  indexEdges,
  joinNodeImpact,
  layoutGraph,
  markNodes,
  neighbours,
  nodeAt,
  toWorld,
  zoomAt,
  type Graph,
  type GraphNode,
} from './graphModel';
import type { Impact, Matrix } from './model';

const node = (key: string, cell: string, file = 'a.rs', line = 1): GraphNode => ({ key, name: key, kind: 'struct', cell, file, line });

const matrix = {
  languages: [],
  layers: [
    { id: 'web', label: 'web', order: 1 },
    { id: 'domain', label: 'domain', order: 2 },
  ],
  domains: ['routes', 'core'],
  cells: [
    { id: 'web:routes', layer: 'web', domain: 'routes', size: 2, members: [] },
    { id: 'domain:core', layer: 'domain', domain: 'core', size: 1, members: [] },
  ],
  edges: [],
  kindEdges: [],
  placed: 3,
} satisfies Matrix;

const nodes = [node('n0', 'domain:core'), node('n1', 'web:routes', 'b.rs', 9), node('n2', 'web:routes', 'a.rs', 2), node('n3', 'ghost:cell')];

describe('layoutGraph', () => {
  const layout = layoutGraph(nodes, matrix);

  it('stacks layers in matrix order with unknown cells in a last band', () => {
    expect(layout.bands.map((band) => band.layer)).toEqual(['web', 'domain', 'unplaced']);
    expect(layout.boxes.map((box) => box.cellId)).toEqual(['web:routes', 'domain:core', 'ghost:cell']);
  });

  it('places every node inside its own box, in file and line order', () => {
    nodes.forEach((_, index) => {
      const box = layout.boxes[layout.boxOf[index] ?? -1];
      expect(box?.nodes).toContain(index);
      expect(layout.px[index]).toBeGreaterThan(box?.x ?? Infinity);
      expect(layout.px[index]).toBeLessThan((box?.x ?? 0) + (box?.w ?? 0));
      expect(layout.py[index]).toBeGreaterThan(box?.y ?? Infinity);
      expect(layout.py[index]).toBeLessThan((box?.y ?? 0) + (box?.h ?? 0));
    });
    expect(layout.boxes[0]?.nodes).toEqual([2, 1]);
  });

  it('never overlaps two boxes of a layer', () => {
    const big = Array.from({ length: 800 }, (_, index) => node(`k${index}`, `web:d${index % 37}`));
    const packed = layoutGraph(big, null);
    for (let a = 0; a < packed.boxes.length; a += 1) {
      for (let b = a + 1; b < packed.boxes.length; b += 1) {
        const p = packed.boxes[a];
        const q = packed.boxes[b];
        if (!p || !q) continue;
        const apart = p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y;
        expect(apart).toBe(true);
      }
    }
  });

  it('lays out an empty graph without throwing', () => {
    const empty = layoutGraph([], null);
    expect(empty.boxes).toEqual([]);
    expect(empty.height).toBe(0);
  });

  it('lays out 5000 nodes quickly', () => {
    const many = Array.from({ length: 5000 }, (_, index) => node(`k${index}`, `web:d${index % 400}`, `f${index % 50}.rs`, index));
    const start = performance.now();
    layoutGraph(many, null);
    expect(performance.now() - start).toBeLessThan(500);
  });
});

describe('edges and hit testing', () => {
  const edges: Graph['edges'] = [
    { from: 'n0', to: 'n1', kind: 'uses', weight: 1 },
    { from: 'n1', to: 'n0', kind: 'calls', weight: 1 },
    { from: 'n1', to: 'gone', kind: 'uses', weight: 1 },
    { from: 'n2', to: 'n2', kind: 'uses', weight: 1 },
  ];
  const index = indexEdges(nodes, edges);

  it('drops edges whose end is not a node', () => {
    expect(index.from.length).toBe(3);
  });

  it('lists outgoing then incoming neighbours and counts a self-loop once', () => {
    expect(neighbours(index, 1).map((item) => [item.node, item.direction])).toEqual([
      [0, 'out'],
      [0, 'in'],
    ]);
    expect(neighbours(index, 2)).toEqual([{ node: 2, kind: 'uses', direction: 'out' }]);
  });

  it('finds the nearest node and the box under a point', () => {
    const layout = layoutGraph(nodes, matrix);
    const x = layout.px[0] ?? 0;
    const y = layout.py[0] ?? 0;
    expect(nodeAt(layout, x + 1, y, 4)).toBe(0);
    expect(nodeAt(layout, x + 500, y, 4)).toBe(-1);
    expect(boxAt(layout, x, y)).toBe(layout.boxOf[0]);
    expect(boxAt(layout, -100, -100)).toBe(-1);
  });
});

describe('view maths', () => {
  it('keeps the world point under the cursor fixed while zooming', () => {
    const view = { x: 30, y: -10, k: 1 };
    const before = toWorld(view, 200, 120);
    const after = toWorld(zoomAt(view, 2, 200, 120), 200, 120);
    expect(after[0]).toBeCloseTo(before[0]);
    expect(after[1]).toBeCloseTo(before[1]);
  });

  it('clamps the zoom', () => {
    expect(zoomAt({ x: 0, y: 0, k: 1 }, 1e6, 0, 0).k).toBe(8);
    expect(zoomAt({ x: 0, y: 0, k: 1 }, 1e-6, 0, 0).k).toBe(0.05);
  });

  it('centres a rectangle in the viewport', () => {
    const view = fitRect({ x: 100, y: 50, w: 200, h: 100 }, 600, 400, 0);
    expect(view.k).toBe(3);
    expect(toWorld(view, 300, 200)).toEqual([200, 100]);
  });
});

describe('impact overlay', () => {
  const impact: Impact = {
    base: 'HEAD',
    changedFiles: 1,
    deletedFiles: [],
    changedEntities: ['n0'],
    changedCells: ['domain:core'],
    impactedCells: [],
    reached: [
      { key: 'n1', name: 'n1', cell: 'web:routes', distance: 2 },
      { key: 'n0', name: 'n0', cell: 'domain:core', distance: 1 },
    ],
    reachedTotal: 0,
    unplacedKeys: [],
  };

  it('marks changed entities over reached ones, joined on the entity key', () => {
    const marks = joinNodeImpact(impact);
    expect(marks.get('n0')).toEqual({ status: 'changed', distance: 0 });
    expect(Array.from(markNodes(nodes, marks))).toEqual([2, 1, 0, 0]);
    expect(joinNodeImpact(null).size).toBe(0);
  });

  it('titles a cell without its layer prefix', () => {
    expect(cellTitle('web:routes.agents')).toBe('routes.agents');
    expect(cellTitle('plain')).toBe('plain');
  });
});
