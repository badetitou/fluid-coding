import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { StructureMatrix } from './generated';
import { structureMatrixSchema } from './structure-matrix';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(): unknown {
  return JSON.parse(
    readFileSync(resolve(fixtureDir, 'structure-matrix.json'), 'utf8'),
  ) as unknown;
}

describe('structure matrix fixture', () => {
  it('parses through the generated type and the boundary schema', () => {
    const matrix: StructureMatrix = structureMatrixSchema.parse(loadFixture());

    expect(matrix.project).toBe('fluid-sample');
    expect(matrix.cells).toHaveLength(5);
    expect(matrix.stats.files).toBe(5);
    expect(matrix.cells.every((cell) => cell.symbols > 0)).toBe(true);
    expect(matrix.cells.every((cell) => (cell.files ?? 0) > 0)).toBe(true);
  });

  it('keeps cell identity, file totals and ordering stable', () => {
    const matrix = structureMatrixSchema.parse(loadFixture());
    const layerOrder = new Map(matrix.layers.map((layer) => [layer.id, layer.order]));

    const files = matrix.cells.reduce((sum, cell) => sum + (cell.files ?? 0), 0);
    expect(files).toBe(matrix.stats.files);

    expect(matrix.domains).toEqual([...matrix.domains].sort());
    expect(matrix.layers.map((layer) => [layer.order, layer.id])).toEqual(
      [...matrix.layers.map((layer) => [layer.order, layer.id] as const)].sort((a, b) => {
        return a[0] - b[0] || a[1].localeCompare(b[1]);
      }),
    );

    const cells = matrix.cells.map((cell) => {
      return [layerOrder.get(cell.layer) ?? -1, cell.layer, cell.domain] as const;
    });
    expect(cells).toEqual(
      [...cells].sort((a, b) => a[0] - b[0] || a[1].localeCompare(b[1]) || a[2].localeCompare(b[2])),
    );
    expect(matrix.cells.every((cell) => cell.id === `${cell.layer}:${cell.domain}`)).toBe(true);
  });
});
