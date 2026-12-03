import { describe, expect, it } from 'vitest';
import { ApiRequestError } from '../../api/client';
import { mockStructureMatrix } from '../../mock/structureMatrix';
import {
  cellDegrees,
  cellLabel,
  cellRelations,
  failureOf,
  isStructureAbsent,
  layerSymbols,
  matrixGrid,
} from './model';

const matrix = mockStructureMatrix;

describe('matrixGrid', () => {
  it('finds a non-empty cell by layer and domain and reports empty positions as undefined', () => {
    const grid = matrixGrid(matrix);
    const index = grid.indexAt('business', 'billing');
    expect(index).toBeDefined();
    expect(matrix.cells[index!]!.id).toBe('business:billing');
    expect(grid.indexAt('entry', 'billing')).toBeUndefined();
  });
});

describe('cellRelations', () => {
  it('lists outgoing and incoming edges with their weights', () => {
    const account = matrixGrid(matrix).indexAt('business', 'account')!;
    const relations = cellRelations(matrix, account);
    expect(relations.outgoing.map((relation) => relation.weight)).toEqual([2]);
    expect(relations.incoming.map((relation) => matrix.cells[relation.cell]!.id)).toEqual([
      'entry:account',
    ]);
    expect(relations.weight).toBe(3);
  });

  it('returns no relations for a cell nothing touches', () => {
    const relations = cellRelations(matrix, matrixGrid(matrix).indexAt('business', 'billing')!);
    expect(relations.outgoing).toEqual([]);
    expect(relations.incoming).toEqual([]);
    expect(relations.weight).toBe(0);
  });
});

describe('cellDegrees', () => {
  it('counts every edge end on each cell, matching cellRelations', () => {
    const degrees = cellDegrees(matrix);
    matrix.cells.forEach((_, index) => {
      const relations = cellRelations(matrix, index);
      expect(degrees[index]).toBe(relations.outgoing.length + relations.incoming.length);
    });
  });
});

describe('layerSymbols and cellLabel', () => {
  it('sums the symbols of a layer and labels a cell by layer and domain', () => {
    expect(layerSymbols(matrix, 'business')).toBe(3);
    expect(cellLabel(matrix.cells[0]!)).toBe('entry / account');
  });
});

describe('failureOf and isStructureAbsent', () => {
  it('keeps the server code of a refused request', () => {
    const failure = failureOf(new ApiRequestError('structure not installed', 'structure_not_installed'));
    expect(failure).toEqual({ code: 'structure_not_installed', message: 'structure not installed' });
    expect(isStructureAbsent(failure)).toBe(true);
  });

  it('reports an unexpected error without a code', () => {
    const failure = failureOf(new Error('offline'));
    expect(failure).toEqual({ code: null, message: 'offline' });
    expect(isStructureAbsent(failure)).toBe(false);
  });
});
