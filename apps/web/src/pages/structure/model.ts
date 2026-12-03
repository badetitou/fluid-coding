import type { StructureCell, StructureLayer, StructureMatrix } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';

// Pure reading of the Structure matrix the server sends. Nothing here classifies symbols or
// recomputes edges: it only indexes the contract for the views (ADR-0061, AGENTS.md rule 1).

export const STRUCTURE_INSTALL_COMMAND =
  'cargo install --git https://github.com/badetitou/Structure --tag v0.3.5 structure-cli';
export const STRUCTURE_REPO_URL = 'https://github.com/badetitou/Structure';

export interface MatrixGrid {
  layers: StructureLayer[];
  domains: string[];
  /** Index into `matrix.cells` of the cell at this layer and domain, when the cell is not empty. */
  indexAt(layerId: string, domain: string): number | undefined;
}

export function matrixGrid(matrix: StructureMatrix): MatrixGrid {
  const positions = new Map<string, number>();
  matrix.cells.forEach((cell, index) => positions.set(positionKey(cell.layer, cell.domain), index));
  return {
    layers: matrix.layers,
    domains: matrix.domains,
    indexAt: (layerId, domain) => positions.get(positionKey(layerId, domain)),
  };
}

function positionKey(layerId: string, domain: string): string {
  return `${layerId}\u0000${domain}`;
}

export function cellLabel(cell: StructureCell): string {
  return `${cell.layer} / ${cell.domain}`;
}

/** Symbols of one layer, summed over its non-empty cells. */
export function layerSymbols(matrix: StructureMatrix, layerId: string): number {
  return matrix.cells
    .filter((cell) => cell.layer === layerId)
    .reduce((sum, cell) => sum + cell.symbols, 0);
}

export interface Relation {
  /** Index into `matrix.cells` of the other end. */
  cell: number;
  weight: number;
}

export interface CellRelations {
  outgoing: Relation[];
  incoming: Relation[];
  weight: number;
}

/** Call/use edges touching one cell, from the combined `edges` groups (HTTP and RPC are not merged). */
export function cellRelations(matrix: StructureMatrix, index: number): CellRelations {
  const outgoing: Relation[] = [];
  const incoming: Relation[] = [];
  for (const group of matrix.edges) {
    for (const [target, weight] of group.targets) {
      if (group.from === index) outgoing.push({ cell: target, weight });
      if (target === index) incoming.push({ cell: group.from, weight });
    }
  }
  const weight = [...outgoing, ...incoming].reduce((sum, relation) => sum + relation.weight, 0);
  return { outgoing, incoming, weight };
}

/** Edge count (in and out) per cell index, computed in one pass over the edges. */
export function cellDegrees(matrix: StructureMatrix): number[] {
  const degrees = matrix.cells.map(() => 0);
  for (const group of matrix.edges) {
    degrees[group.from] = (degrees[group.from] ?? 0) + group.targets.length;
    for (const [target] of group.targets) degrees[target] = (degrees[target] ?? 0) + 1;
  }
  return degrees;
}

/** A refused or failed load, with the server's stable code when it has one. */
export interface StructureFailure {
  code: string | null;
  message: string;
}

export const STRUCTURE_NOT_INSTALLED = 'structure_not_installed';

export function failureOf(error: unknown): StructureFailure {
  if (error instanceof ApiRequestError) return { code: error.code, message: error.message };
  return { code: null, message: error instanceof Error ? error.message : String(error) };
}

export function isStructureAbsent(failure: StructureFailure): boolean {
  return failure.code === STRUCTURE_NOT_INSTALLED;
}
