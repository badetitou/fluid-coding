import type { CodeGraphView, Impact } from '@fluid-coding/contracts';

/** Mock-mode stand-in for `GET /api/code-graph`: four entities over three cells and one external. */
export const mockCodeGraphView: CodeGraphView = {
  generation: 'mock-gen-1',
  nodes: [
    {
      key: 'src/tags/TagService.ts#TagService',
      name: 'TagService',
      kind: 'class',
      file: 'src/tags/TagService.ts',
      line: 4,
      cell: 'business:tags',
      external: false,
      inDegree: 2,
      outDegree: 1,
    },
    {
      key: 'src/tags/TagStore.ts#TagStore',
      name: 'TagStore',
      kind: 'class',
      file: 'src/tags/TagStore.ts',
      line: 0,
      cell: 'persistence:tags',
      external: false,
      inDegree: 1,
      outDegree: 1,
    },
    {
      key: 'src/server/routes.ts#registerRoutes',
      name: 'registerRoutes',
      kind: 'method',
      file: 'src/server/routes.ts',
      line: 12,
      cell: 'entry:workspace',
      external: false,
      inDegree: 0,
      outDegree: 1,
    },
    {
      key: 'npm:zod#z',
      name: 'z',
      kind: 'unknown',
      file: null,
      line: null,
      cell: null,
      external: true,
      inDegree: 0,
      outDegree: 0,
    },
  ],
  edges: [
    { from: 0, to: 1, kind: 'calls' },
    { from: 2, to: 0, kind: 'calls' },
    { from: 1, to: 0, kind: 'references' },
  ],
  unresolvedEdges: 0,
};

/** Mock-mode stand-in for `GET /api/impact`: the business cell changed, the entry cell is one hop away. */
export const mockGraphImpact: Impact = {
  base: 'main',
  head: null,
  changedFiles: ['src/tags/TagService.ts'],
  changedSymbols: ['src/tags/TagService.ts#TagService'],
  changedCells: ['business:tags'],
  impactedCells: [
    { id: 'entry:workspace', distance: 1 },
    { id: 'persistence:tags', distance: 1 },
  ],
  warnings: [],
};
