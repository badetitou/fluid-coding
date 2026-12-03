import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { CodeGraphView } from './generated';
import { codeGraphViewSchema } from './code-graph-view';

const fixturePath = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../fixtures/contracts/code-graph-view.json',
);

function loadFixture(): unknown {
  return JSON.parse(readFileSync(fixturePath, 'utf8')) as unknown;
}

describe('code graph view contract', () => {
  it('parses the shared fixture through the generated type and the boundary schema', () => {
    const view: CodeGraphView = codeGraphViewSchema.parse(loadFixture());
    expect(view.generation).toBe('fixture-gen-1');
    expect(view.nodes).toHaveLength(4);
    expect(view.edges).toHaveLength(3);
    expect(view.unresolvedEdges).toBe(1);
  });

  it('keeps the degrees consistent with the edges', () => {
    const view = codeGraphViewSchema.parse(loadFixture());
    const outTotal = view.nodes.reduce((sum, node) => sum + node.outDegree, 0);
    const inTotal = view.nodes.reduce((sum, node) => sum + node.inDegree, 0);
    expect(outTotal).toBe(view.edges.length);
    expect(inTotal).toBe(view.edges.length);
  });

  it('gives an unassigned or external node a null cell and location', () => {
    const view = codeGraphViewSchema.parse(loadFixture());
    const external = view.nodes.find((node) => node.external);
    expect(external?.cell).toBeNull();
    expect(external?.file).toBeNull();
    expect(external?.line).toBeNull();
  });

  it('rejects an edge that points outside the nodes', () => {
    const broken = { ...(loadFixture() as object), edges: [{ from: 0, to: 9, kind: 'calls' }] };
    expect(codeGraphViewSchema.safeParse(broken).success).toBe(false);
  });

  it('rejects an unknown field, so a contract change is explicit', () => {
    const extra = { ...(loadFixture() as object), surprise: true };
    expect(codeGraphViewSchema.safeParse(extra).success).toBe(false);
  });
});
