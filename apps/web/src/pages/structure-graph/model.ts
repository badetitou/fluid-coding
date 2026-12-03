import type { CodeGraphNode, CodeGraphView, Impact } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';

// Pure view model of the Structure graph tab. The graph and the impact come from the server; this file
// only indexes them for the overlay, orders the rows and reads failures. It never recomputes edges or
// cells (AGENTS.md rule 1).

/** How one node sits against the impact of the change, read through its matrix cell id. */
export interface NodeOverlay {
  /** The node's cell is one of the changed cells. */
  changed: boolean;
  /** Cell hops from the change, when `/api/impact` reaches the node's cell. */
  distance: number | null;
}

export type OverlayOf = (cell: string | null) => NodeOverlay;

const NOT_IMPACTED: NodeOverlay = { changed: false, distance: null };

/** Overlay lookup by cell id, the same identity the matrix tab and `/api/impact` use. */
export function overlayIndex(impact: Impact): OverlayOf {
  const changed = new Set(impact.changedCells);
  const distance = new Map(impact.impactedCells.map((cell) => [cell.id, cell.distance]));
  return (cell) => {
    if (cell === null) return NOT_IMPACTED;
    return { changed: changed.has(cell), distance: distance.get(cell) ?? null };
  };
}

export function overlayLabel(overlay: NodeOverlay): string {
  if (overlay.changed) return 'changed';
  if (overlay.distance !== null) return `distance ${overlay.distance}`;
  return 'not impacted';
}

/** Rank for ordering: changed cells first, then impacted cells by distance, then everything else. */
function rankOf(overlay: NodeOverlay): number {
  if (overlay.changed) return 0;
  return overlay.distance ?? Number.POSITIVE_INFINITY;
}

/**
 * Node indices in display order. Changed cells come first, then impacted cells by distance, then the
 * rest in graph order. `impactedOnly` keeps only the changed and impacted nodes.
 */
export function rowOrder(view: CodeGraphView, overlayOf: OverlayOf, impactedOnly: boolean): number[] {
  const ranked = view.nodes
    .map((node, index) => ({ index, rank: rankOf(overlayOf(node.cell)) }))
    .filter((row) => !impactedOnly || Number.isFinite(row.rank));
  ranked.sort((left, right) =>
    left.rank === right.rank ? left.index - right.index : left.rank < right.rank ? -1 : 1,
  );
  return ranked.map((row) => row.index);
}

export const ROW_HEIGHT = 40;
export const VIEWPORT_HEIGHT = 480;
const OVERSCAN = 8;

/** The row range to render for a scroll position: the visible rows plus a margin on each side. */
export function visibleRows(scrollTop: number, count: number): { start: number; end: number } {
  const first = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT));
  const start = Math.max(0, first - OVERSCAN);
  const end = Math.min(count, first + Math.ceil(VIEWPORT_HEIGHT / ROW_HEIGHT) + OVERSCAN);
  return { start, end: Math.max(start, end) };
}

/** Where a node is drawn: its file and start line, or `null` when the provider gave no location. */
export function locationOf(node: CodeGraphNode): string | null {
  if (node.file === null) return null;
  return node.line === null ? node.file : `${node.file}:${node.line}`;
}

/** A refused or failed load, with the server's stable code when it has one. */
export interface GraphFailure {
  code: string | null;
  message: string;
}

export function failureOf(error: unknown): GraphFailure {
  if (error instanceof ApiRequestError) return { code: error.code, message: error.message };
  return { code: null, message: error instanceof Error ? error.message : String(error) };
}
