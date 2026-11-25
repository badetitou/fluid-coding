import { cells, edges, glyphs, tags } from '../mock/data';
import type { Cell, Edge, Glyph, TagRow } from '../mock/data';

export type CellState = 'changed' | 'impacted-1' | 'impacted-2' | 'stable';

export function cellState(cell: Cell): CellState {
  if (cell.changed) return 'changed';
  if (cell.distance === 1) return 'impacted-1';
  if (cell.distance !== undefined && cell.distance > 1) return 'impacted-2';
  return 'stable';
}

export function stateLabel(state: CellState): string {
  switch (state) {
    case 'changed':
      return 'changed';
    case 'impacted-1':
      return 'impact d1';
    case 'impacted-2':
      return 'impact d2';
    case 'stable':
      return 'stable';
  }
}

export function cellSymbols(cellId: string): Glyph[] {
  return glyphs[cellId] ?? [];
}

export interface CellLinks {
  incoming: Edge[];
  outgoing: Edge[];
  weight: number;
}

export function cellLinks(cellId: string): CellLinks {
  const incoming = edges.filter((edge) => edge.to === cellId);
  const outgoing = edges.filter((edge) => edge.from === cellId);
  const weight = [...incoming, ...outgoing].reduce((sum, edge) => sum + edge.weight, 0);
  return { incoming, outgoing, weight };
}

/** Tags attached to a file that hosts at least one symbol of the cell. */
export function tagsForCell(cellId: string): TagRow[] {
  const files = new Set(cellSymbols(cellId).map((glyph) => glyph.file));
  return tags.filter((tag) => files.has(tag.file));
}

export const changedCells = cells.filter((cell) => cell.changed === true);
export const impactedCells = cells.filter(
  (cell) => cell.changed !== true && cell.distance !== undefined,
);

export const matrixStats = {
  cells: cells.length,
  changed: changedCells.length,
  impacted: impactedCells.length,
  symbols: cells.reduce((sum, cell) => sum + cell.size, 0),
  edges: edges.length,
};

export function layerSize(layerId: Cell['layer']): number {
  return cells
    .filter((cell) => cell.layer === layerId)
    .reduce((sum, cell) => sum + cell.size, 0);
}
