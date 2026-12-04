import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  structureGraphResponseSchema,
  structureImpactResponseSchema,
  structureMatrixResponseSchema,
} from './structure';

// Shared with the Rust tests in fluid-core (structure_view.rs).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const load = (name: string): unknown =>
  JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;

describe('structure fixtures', () => {
  it('parses the matrix with members keyed by Model entity keys', () => {
    const response = structureMatrixResponseSchema.parse(load('structure-matrix.json'));
    expect(response.state).toBe('ready');
    expect(response.matrix?.cells[0]?.members).toHaveLength(2);
    expect(response.matrix?.kindEdges[0]?.kind).toBe('uses');
  });

  it('parses the graph', () => {
    const response = structureGraphResponseSchema.parse(load('structure-graph.json'));
    expect(response.graph?.edges).toHaveLength(1);
    expect(response.rulesSource).toBe('file');
  });

  it('parses the impact', () => {
    const response = structureImpactResponseSchema.parse(load('structure-impact.json'));
    expect(response.impact?.impactedCells[0]).toEqual({ id: 'ui:account', distance: 1 });
    expect(response.impact?.unplacedKeys).toEqual([]);
  });

  it('reports each language with its tier', () => {
    const response = structureMatrixResponseSchema.parse(load('structure-matrix.json'));
    expect(response.matrix?.languages.map((l) => [l.language, l.tier])).toEqual([
      ['python', 'generic'],
      ['rust', 'dedicated'],
      ['typescript', 'dedicated'],
    ]);
  });

  it('parses the typed unsupported state Structure itself returns', () => {
    const response = structureMatrixResponseSchema.parse(load('structure-unsupported.json'));
    expect(response.state).toBe('unsupported');
    expect(response.problem?.code).toBe('structure_language_unsupported');
    expect(response.matrix).toBeUndefined();
  });

  it('rejects an unknown state', () => {
    expect(structureMatrixResponseSchema.safeParse({ state: 'maybe' }).success).toBe(false);
  });
});
