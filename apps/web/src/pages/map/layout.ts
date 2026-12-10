import type { MapData, MapNode } from './model';
import { nodeLabel, stateOf } from './model';

// Deterministic geometry for the map, so the same answer always draws the same boxes: children of an open
// container packed in a grid, top-level boxes in rows with dependents above their dependencies. This is
// placement only; which boxes exist and which edges join them is the server's answer.

export interface Size {
  w: number;
  h: number;
}
export interface Point {
  x: number;
  y: number;
}

const PAD = 16;
const HEAD = 40;
const GAP = 26;
const ROW_GAP = 50;
const COLUMN_GAP = 44;
const ROW_WIDTH = 1000;
const CHAR = 7;

/** The size a box gets, from its label: Cytoscape draws it at exactly this size. */
export function boxSize(node: MapNode, tagMode: boolean, showChanges: boolean): Size {
  const label = nodeLabel(node, tagMode, showChanges);
  const longest = Math.max(...label.split('\n').map((line) => Array.from(line).length));
  const leaf = stateOf(node, tagMode) !== 'open';
  return {
    w: Math.min(220, Math.max(72, longest * CHAR + 28)) + 4,
    h: (tagMode ? 52 : leaf && node.size > 1 ? 36 : 30) + 4,
  };
}

/** Centres of the boxes that hold no other box; an open container is sized by what it holds. */
export function layoutMap(map: MapData, size: (node: MapNode) => Size): Map<string, Point> {
  const kids = new Map<string, string[]>();
  const parentOf = new Map<string, string | undefined>();
  const top: string[] = [];
  for (const node of map.nodes) {
    kids.set(node.key, []);
    parentOf.set(node.key, node.parent);
  }
  for (const node of map.nodes) (node.parent ? kids.get(node.parent) : top)?.push(node.key);
  const nodes = new Map(map.nodes.map((node) => [node.key, node]));

  const sizes = new Map<string, Size>();
  const offsets = new Map<string, Point>();
  const measure = (key: string): Size => {
    const children = kids.get(key) ?? [];
    const node = nodes.get(key);
    if (!node) return { w: 0, h: 0 };
    if (children.length === 0) {
      const own = size(node);
      sizes.set(key, own);
      return own;
    }
    const cells = children.map(measure);
    const columns = Math.ceil(Math.sqrt(children.length));
    const rows = Math.ceil(children.length / columns);
    const widths: number[] = [];
    const heights: number[] = [];
    cells.forEach((cell, i) => {
      widths[i % columns] = Math.max(widths[i % columns] ?? 0, cell.w);
      heights[Math.floor(i / columns)] = Math.max(heights[Math.floor(i / columns)] ?? 0, cell.h);
    });
    const x = prefix(widths);
    const y = prefix(heights);
    children.forEach((child, i) => {
      const column = i % columns;
      const row = Math.floor(i / columns);
      offsets.set(child, {
        x: PAD + (x[column] ?? 0) + (widths[column] ?? 0) / 2,
        y: HEAD + (y[row] ?? 0) + (heights[row] ?? 0) / 2,
      });
    });
    const total = { w: 2 * PAD + (x[columns] ?? 0) - GAP, h: HEAD + PAD + (y[rows] ?? 0) - GAP };
    sizes.set(key, total);
    return total;
  };
  top.forEach(measure);

  const rootOf = (key: string): string => {
    let at = key;
    for (let parent = parentOf.get(at); parent; parent = parentOf.get(at)) at = parent;
    return at;
  };
  const levels = new Map(top.map((key) => [key, 0]));
  for (let pass = 0; pass < top.length; pass += 1) {
    for (const edge of map.edges) {
      const from = rootOf(edge.from);
      const to = rootOf(edge.to);
      const level = levels.get(from) ?? 0;
      if (from !== to && (levels.get(to) ?? 0) <= level && level < top.length) levels.set(to, level + 1);
    }
  }
  const rows = new Map<number, string[]>();
  for (const key of top) rows.set(levels.get(key) ?? 0, [...(rows.get(levels.get(key) ?? 0) ?? []), key]);
  const lines: string[][] = [];
  for (const level of [...rows.keys()].sort((a, b) => a - b)) {
    let line: string[] = [];
    let width = 0;
    for (const key of rows.get(level) ?? []) {
      const w = sizes.get(key)?.w ?? 0;
      if (line.length > 0 && width + w > ROW_WIDTH) {
        lines.push(line);
        line = [];
        width = 0;
      }
      line.push(key);
      width += w + COLUMN_GAP;
    }
    lines.push(line);
  }

  const placed = new Map<string, Point>();
  const settle = (key: string, centre: Point) => {
    const children = kids.get(key) ?? [];
    const own = sizes.get(key);
    if (children.length === 0 || !own) {
      placed.set(key, centre);
      return;
    }
    const origin = { x: centre.x - own.w / 2, y: centre.y - own.h / 2 };
    for (const child of children) {
      const offset = offsets.get(child);
      if (offset) settle(child, { x: origin.x + offset.x, y: origin.y + offset.y });
    }
  };
  let y = 0;
  for (const line of lines) {
    const height = Math.max(0, ...line.map((key) => sizes.get(key)?.h ?? 0));
    const span = line.reduce((sum, key) => sum + (sizes.get(key)?.w ?? 0) + COLUMN_GAP, -COLUMN_GAP);
    let x = -span / 2;
    for (const key of line) {
      const w = sizes.get(key)?.w ?? 0;
      settle(key, { x: x + w / 2, y: y + height / 2 });
      x += w + COLUMN_GAP;
    }
    y += height + ROW_GAP;
  }
  return placed;
}

/** Running offsets of a list of cell sizes: `[0, a + gap, a + b + 2 gap, ...]`. */
function prefix(sizes: readonly number[]): number[] {
  const offsets = [0];
  sizes.forEach((value, i) => offsets.push((offsets[i] ?? 0) + value + GAP));
  return offsets;
}

export interface Rect {
  key: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/**
 * Whether the straight line between two box centres runs through the inside of one of `boxes`, other
 * than a box that holds an end. Such an edge is drawn faint, so it does not read as a relation to the
 * box it passes behind.
 */
export function passesBehind(from: Point, to: Point, boxes: readonly Rect[], ends: ReadonlySet<string>): boolean {
  const STEPS = 16;
  return boxes.some((box) => {
    if (ends.has(box.key)) return false;
    for (let i = 1; i < STEPS; i += 1) {
      const x = from.x + ((to.x - from.x) * i) / STEPS;
      const y = from.y + ((to.y - from.y) * i) / STEPS;
      if (x > box.x1 + 4 && x < box.x2 - 4 && y > box.y1 + 4 && y < box.y2 - 4) return true;
    }
    return false;
  });
}
