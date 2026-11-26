import type { WorkspaceData } from '../data/workspace';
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

export function cellSymbols(ws: WorkspaceData, cellId: string): Glyph[] {
  return ws.glyphs[cellId] ?? [];
}

/** Symbols shown in the inspector. Tests and build scripts are classified by the server; we only filter. */
export function visibleSymbols(symbols: Glyph[], includeNonSource: boolean): Glyph[] {
  return includeNonSource ? symbols : symbols.filter((glyph) => glyph.role === undefined);
}

export function nonSourceCount(symbols: Glyph[]): number {
  return symbols.filter((glyph) => glyph.role !== undefined).length;
}

export interface CellLinks {
  incoming: Edge[];
  outgoing: Edge[];
  weight: number;
}

export function cellLinks(ws: WorkspaceData, cellId: string): CellLinks {
  const incoming = ws.edges.filter((edge) => edge.to === cellId);
  const outgoing = ws.edges.filter((edge) => edge.from === cellId);
  const weight = [...incoming, ...outgoing].reduce((sum, edge) => sum + edge.weight, 0);
  return { incoming, outgoing, weight };
}

/** Tags attached to a file that hosts at least one symbol of the cell. */
export function tagsForCell(ws: WorkspaceData, cellId: string): TagRow[] {
  const files = new Set(cellSymbols(ws, cellId).map((glyph) => glyph.file));
  return ws.tags.filter((tag) => files.has(tag.file));
}

export interface MatrixStats {
  cells: number;
  changed: number;
  impacted: number;
  symbols: number;
  edges: number;
}

export function matrixStats(ws: WorkspaceData): MatrixStats {
  return {
    cells: ws.cells.length,
    changed: ws.cells.filter((cell) => cell.changed === true).length,
    impacted: ws.cells.filter((cell) => cell.changed !== true && cell.distance !== undefined).length,
    symbols: ws.cells.reduce((sum, cell) => sum + cell.size, 0),
    edges: ws.edges.length,
  };
}

export function layerSize(ws: WorkspaceData, layerId: string): number {
  return ws.cells
    .filter((cell) => cell.layer === layerId)
    .reduce((sum, cell) => sum + cell.size, 0);
}
