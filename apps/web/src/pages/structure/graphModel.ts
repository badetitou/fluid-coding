import type { StructureGraphResponse } from '@fluid-coding/contracts';
import type { Impact, ImpactMark, Matrix } from './model';

// Geometry for the Structure graph tab. The contract carries no positions, so nodes are packed in
// boxes (one per cell, from the contract) stacked in layer bands (from the matrix): a plain shelf
// packing, with no graph semantics. A layout that follows edges belongs to the backend.

export type Graph = NonNullable<StructureGraphResponse['graph']>;
export type GraphNode = Graph['nodes'][number];

export const STEP = 8;
const PAD = 10;
const TITLE = 16;
const GAP = 14;
const BAND_GAP = 40;
const MIN_BOX = 96;

export interface Box {
  cellId: string;
  layer: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Node indices of the box, in packing order. */
  nodes: number[];
}

export interface Band {
  layer: string;
  label: string;
  y: number;
  h: number;
}

export interface GraphLayout {
  boxes: Box[];
  bands: Band[];
  /** Node centre in world units, by node index. */
  px: Float32Array;
  py: Float32Array;
  /** Box index of each node. */
  boxOf: Int32Array;
  width: number;
  height: number;
}

interface Placement {
  cellId: string;
  layer: string;
  order: number;
  nodes: number[];
}

/** Cells by layer order then domain order; cells the matrix does not know go to a last `unplaced` layer. */
function placements(nodes: GraphNode[], matrix: Matrix | null): Placement[] {
  const byCell = new Map<string, number[]>();
  nodes.forEach((node, index) => {
    const list = byCell.get(node.cell);
    if (list) list.push(index);
    else byCell.set(node.cell, [index]);
  });
  const layerOrder = new Map(matrix?.layers.map((layer) => [layer.id, layer.order]));
  const domainRank = new Map(matrix?.domains.map((domain, index) => [domain, index]));
  const known = new Map(matrix?.cells.map((cell) => [cell.id, cell]));
  const result: Placement[] = [];
  for (const [cellId, indices] of byCell) {
    const cell = known.get(cellId);
    const layer = cell?.layer ?? 'unplaced';
    const order = (layerOrder.get(layer) ?? Number.MAX_SAFE_INTEGER) * 100_000 + (domainRank.get(cell?.domain ?? '') ?? 99_999);
    const sorted = [...indices].sort((a, b) => (nodes[a]?.file ?? '').localeCompare(nodes[b]?.file ?? '') || (nodes[a]?.line ?? 0) - (nodes[b]?.line ?? 0));
    result.push({ cellId, layer, order, nodes: sorted });
  }
  return result.sort((a, b) => a.order - b.order || a.cellId.localeCompare(b.cellId));
}

/** A square-ish grid of nodes, never narrower than a title needs. */
function boxSize(count: number): { w: number; h: number; columns: number } {
  const columns = Math.max(1, Math.ceil(Math.sqrt(count)));
  const rows = Math.ceil(count / columns);
  return { w: Math.max(MIN_BOX, columns * STEP + 2 * PAD), h: rows * STEP + 2 * PAD + TITLE, columns };
}

export function layoutGraph(nodes: GraphNode[], matrix: Matrix | null): GraphLayout {
  const px = new Float32Array(nodes.length);
  const py = new Float32Array(nodes.length);
  const boxOf = new Int32Array(nodes.length).fill(-1);
  const all = placements(nodes, matrix);
  // Wide enough that the whole map is about 1.6 times wider than tall, whatever the cell count.
  const area = all.reduce((sum, item) => {
    const { w, h } = boxSize(item.nodes.length);
    return sum + (w + GAP) * (h + GAP);
  }, 0);
  const rowWidth = Math.max(900, Math.sqrt(area * 1.6));
  const labels = new Map(matrix?.layers.map((layer) => [layer.id, layer.label]));
  const boxes: Box[] = [];
  const bands: Band[] = [];
  let top = 0;
  let width = 0;
  for (const layer of [...new Set(all.map((item) => item.layer))]) {
    let x = 0;
    let y = top;
    let shelf = 0;
    for (const item of all.filter((candidate) => candidate.layer === layer)) {
      const { w, h, columns } = boxSize(item.nodes.length);
      if (x > 0 && x + w > rowWidth) {
        x = 0;
        y += shelf + GAP;
        shelf = 0;
      }
      const boxIndex = boxes.length;
      item.nodes.forEach((nodeIndex, slot) => {
        px[nodeIndex] = x + PAD + (slot % columns) * STEP + STEP / 2;
        py[nodeIndex] = y + TITLE + PAD + Math.floor(slot / columns) * STEP + STEP / 2;
        boxOf[nodeIndex] = boxIndex;
      });
      boxes.push({ cellId: item.cellId, layer, x, y, w, h, nodes: item.nodes });
      x += w + GAP;
      shelf = Math.max(shelf, h);
      width = Math.max(width, x - GAP);
    }
    bands.push({ layer, label: labels.get(layer) ?? layer, y: top, h: y + shelf - top });
    top = y + shelf + BAND_GAP;
  }
  return { boxes, bands, px, py, boxOf, width, height: Math.max(0, top - BAND_GAP) };
}

// ---------------------------------------------------------------- edges

export interface EdgeIndex {
  from: Uint32Array;
  to: Uint32Array;
  kinds: string[];
  /** Edge ids touching each node, by node index. */
  touching: number[][];
}

/** Edges as node-index pairs; an edge whose end is not a node (a capped node list) is dropped. */
export function indexEdges(nodes: GraphNode[], edges: Graph['edges']): EdgeIndex {
  const position = new Map(nodes.map((node, index) => [node.key, index]));
  const from: number[] = [];
  const to: number[] = [];
  const kinds: string[] = [];
  const touching: number[][] = nodes.map(() => []);
  for (const edge of edges) {
    const a = position.get(edge.from);
    const b = position.get(edge.to);
    if (a === undefined || b === undefined) continue;
    const id = from.length;
    from.push(a);
    to.push(b);
    kinds.push(edge.kind);
    touching[a]?.push(id);
    if (b !== a) touching[b]?.push(id);
  }
  return { from: Uint32Array.from(from), to: Uint32Array.from(to), kinds, touching };
}

// ---------------------------------------------------------------- view

export interface View {
  x: number;
  y: number;
  k: number;
}

export const MIN_ZOOM = 0.05;
export const MAX_ZOOM = 8;

/** Screen pixel to world unit. */
export function toWorld(view: View, sx: number, sy: number): [number, number] {
  return [(sx - view.x) / view.k, (sy - view.y) / view.k];
}

/** Zoom by `factor` keeping the world point under (sx, sy) fixed. */
export function zoomAt(view: View, factor: number, sx: number, sy: number): View {
  const k = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, view.k * factor));
  const [wx, wy] = toWorld(view, sx, sy);
  return { k, x: sx - wx * k, y: sy - wy * k };
}

/** The view that shows a world rectangle centred in a viewport, with a margin. */
export function fitRect(rect: { x: number; y: number; w: number; h: number }, width: number, height: number, margin = 24, maxZoom = MAX_ZOOM): View {
  const k = Math.min(maxZoom, Math.max(MIN_ZOOM, Math.min((width - 2 * margin) / Math.max(1, rect.w), (height - 2 * margin) / Math.max(1, rect.h))));
  return { k, x: (width - rect.w * k) / 2 - rect.x * k, y: (height - rect.h * k) / 2 - rect.y * k };
}

/** The node under a world point within `radius` world units, nearest first; -1 when none. */
export function nodeAt(layout: GraphLayout, wx: number, wy: number, radius: number): number {
  let best = -1;
  let bestDistance = radius * radius;
  for (let index = 0; index < layout.px.length; index += 1) {
    const dx = (layout.px[index] ?? 0) - wx;
    const dy = (layout.py[index] ?? 0) - wy;
    const distance = dx * dx + dy * dy;
    if (distance <= bestDistance) {
      best = index;
      bestDistance = distance;
    }
  }
  return best;
}

/** The box containing a world point, or -1. */
export function boxAt(layout: GraphLayout, wx: number, wy: number): number {
  return layout.boxes.findIndex((box) => wx >= box.x && wx <= box.x + box.w && wy >= box.y && wy <= box.y + box.h);
}

// ---------------------------------------------------------------- impact

/** Node marks from the impact answer: changed entities and the entities the change reaches. */
export function joinNodeImpact(impact: Impact | null): Map<string, ImpactMark> {
  const marks = new Map<string, ImpactMark>();
  if (!impact) return marks;
  for (const item of impact.reached) marks.set(item.key, { status: 'impacted', distance: item.distance });
  for (const key of impact.changedEntities) marks.set(key, { status: 'changed', distance: 0 });
  return marks;
}

/** A cell id without its layer prefix (`web:routes.agents` reads `routes.agents`), for labels only. */
export function cellTitle(cellId: string): string {
  const cut = cellId.indexOf(':');
  return cut >= 0 ? cellId.slice(cut + 1) : cellId;
}

export interface GraphModel {
  nodes: GraphNode[];
  layout: GraphLayout;
  edges: EdgeIndex;
}

/** 0 none, 1 impacted, 2 changed, by node index. */
export function markNodes(nodes: GraphNode[], marks: Map<string, ImpactMark>): Uint8Array {
  const out = new Uint8Array(nodes.length);
  nodes.forEach((node, index) => {
    const mark = marks.get(node.key);
    if (mark) out[index] = mark.status === 'changed' ? 2 : 1;
  });
  return out;
}

export interface Neighbour {
  node: number;
  kind: string;
  direction: 'out' | 'in';
}

/** The nodes linked to one node, outgoing first. */
export function neighbours(edges: EdgeIndex, node: number): Neighbour[] {
  const list: Neighbour[] = [];
  for (const id of edges.touching[node] ?? []) {
    const from = edges.from[id] ?? 0;
    const to = edges.to[id] ?? 0;
    const kind = edges.kinds[id] ?? '';
    if (from === node) list.push({ node: to, kind, direction: 'out' });
    if (to === node && from !== node) list.push({ node: from, kind, direction: 'in' });
  }
  return list.sort((a, b) => (a.direction === b.direction ? 0 : a.direction === 'out' ? -1 : 1));
}
