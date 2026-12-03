import { STEP, cellTitle, type EdgeIndex, type GraphLayout, type View } from './graphModel';
import type { ImpactMark } from './model';

/** Theme colours read from the CSS tokens at draw time, so light and dark follow the active theme. */
export interface Palette {
  ink: string;
  muted: string;
  line: string;
  panel: string;
  accent: string;
  warn: string;
  violet: string;
}

const TOKENS: Record<keyof Palette, string> = {
  ink: '--ink',
  muted: '--ink-3',
  line: '--line',
  panel: '--panel-2',
  accent: '--teal',
  warn: '--amber',
  violet: '--violet',
};

export function readPalette(element: Element): Palette {
  const style = getComputedStyle(element);
  const read = (token: string) => style.getPropertyValue(token).trim() || 'currentColor';
  const palette = {} as Palette;
  for (const key of Object.keys(TOKENS) as (keyof Palette)[]) palette[key] = read(TOKENS[key]);
  return palette;
}

/** 0 none, 1 impacted, 2 changed: one byte per node so the draw loop does no map lookups. */
export type NodeMarks = Uint8Array;

export interface Scene {
  layout: GraphLayout;
  edges: EdgeIndex;
  nodeMarks: NodeMarks;
  /** Null when the overlay is off. */
  cellMarks: Map<string, ImpactMark> | null;
  showEdges: boolean;
  selectedNode: number;
  selectedBox: number;
  hoverNode: number;
}

const EDGE_MIN_ZOOM = 0.1;
const TITLE_MIN_ZOOM = 0.3;

/** One frame. Called on demand (pan, zoom, selection, resize, theme), never on a timer. */
export function drawGraph(context: CanvasRenderingContext2D, width: number, height: number, ratio: number, view: View, scene: Scene, palette: Palette): void {
  const { layout, edges, nodeMarks, cellMarks } = scene;
  const k = view.k;
  context.setTransform(1, 0, 0, 1, 0, 0);
  context.clearRect(0, 0, width * ratio, height * ratio);
  context.setTransform(ratio * k, 0, 0, ratio * k, ratio * view.x, ratio * view.y);
  const left = -view.x / k;
  const top = -view.y / k;
  const right = left + width / k;
  const bottom = top + height / k;
  const px = 1 / k;

  context.textBaseline = 'alphabetic';
  layout.boxes.forEach((box, index) => {
    if (box.x > right || box.x + box.w < left || box.y > bottom || box.y + box.h < top) return;
    const mark = cellMarks?.get(box.cellId);
    context.fillStyle = palette.panel;
    context.strokeStyle = index === scene.selectedBox ? palette.accent : mark ? (mark.status === 'changed' ? palette.warn : palette.violet) : palette.line;
    context.lineWidth = (index === scene.selectedBox || mark ? 2 : 1) * px;
    context.fillRect(box.x, box.y, box.w, box.h);
    context.strokeRect(box.x, box.y, box.w, box.h);
    if (k >= TITLE_MIN_ZOOM) {
      const room = Math.max(4, Math.floor((box.w * k) / 6.5));
      const title = cellTitle(box.cellId);
      context.fillStyle = palette.ink;
      context.font = `600 ${11 * px}px system-ui, sans-serif`;
      context.fillText(title.length > room ? `${title.slice(0, room - 1)}…` : title, box.x + 6 * px, box.y + 12 * px);
    }
  });

  if (scene.showEdges && k >= EDGE_MIN_ZOOM) {
    context.strokeStyle = palette.muted;
    context.globalAlpha = k < 0.3 ? 0.07 : 0.22;
    context.lineWidth = px;
    context.beginPath();
    for (let id = 0; id < edges.from.length; id += 1) {
      const a = edges.from[id] ?? 0;
      const b = edges.to[id] ?? 0;
      const ax = layout.px[a] ?? 0;
      const ay = layout.py[a] ?? 0;
      const bx = layout.px[b] ?? 0;
      const by = layout.py[b] ?? 0;
      if ((ax < left && bx < left) || (ax > right && bx > right) || (ay < top && by < top) || (ay > bottom && by > bottom)) continue;
      context.moveTo(ax, ay);
      context.lineTo(bx, by);
    }
    context.stroke();
    context.globalAlpha = 1;
  }

  if (scene.selectedNode >= 0) {
    context.strokeStyle = palette.accent;
    context.lineWidth = 1.5 * px;
    context.beginPath();
    for (const id of edges.touching[scene.selectedNode] ?? []) {
      const a = edges.from[id] ?? 0;
      const b = edges.to[id] ?? 0;
      context.moveTo(layout.px[a] ?? 0, layout.py[a] ?? 0);
      context.lineTo(layout.px[b] ?? 0, layout.py[b] ?? 0);
    }
    context.stroke();
  }

  // Layer labels last, with a halo, so a dense overview never buries them.
  context.font = `700 ${12 * px}px system-ui, sans-serif`;
  context.lineJoin = 'round';
  for (const band of layout.bands) {
    if (band.y + band.h < top || band.y > bottom) continue;
    const label = band.label.toUpperCase();
    const x = Math.max(left, 0) + 4 * px;
    const y = band.y - 6 * px;
    context.lineWidth = 4 * px;
    context.strokeStyle = palette.panel;
    context.strokeText(label, x, y);
    context.fillStyle = palette.ink;
    context.fillText(label, x, y);
  }

  const base = Math.max(STEP * 0.55, 1.5 * px);
  for (let index = 0; index < layout.px.length; index += 1) {
    const x = layout.px[index] ?? 0;
    const y = layout.py[index] ?? 0;
    if (x < left || x > right || y < top || y > bottom) continue;
    const mark = nodeMarks[index] ?? 0;
    const size = mark === 2 ? base * 1.5 : base;
    context.fillStyle = mark === 2 ? palette.warn : mark === 1 ? palette.violet : palette.muted;
    context.fillRect(x - size / 2, y - size / 2, size, size);
  }

  for (const index of [scene.hoverNode, scene.selectedNode]) {
    if (index < 0) continue;
    const size = base * 2;
    context.strokeStyle = index === scene.selectedNode ? palette.accent : palette.ink;
    context.lineWidth = 2 * px;
    context.strokeRect((layout.px[index] ?? 0) - size / 2, (layout.py[index] ?? 0) - size / 2, size, size);
  }
}
