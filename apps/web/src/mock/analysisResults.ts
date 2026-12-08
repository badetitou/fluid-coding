import type { PluginGroups, PluginResult } from '@fluid-coding/contracts';
import { mockAiReviewResult } from './aiReview';
import { mockAnnotations } from './annotations';
import { mockFindingsResult } from './findings';

// Mock-mode stand-ins for the three built-in analyses that have a review tab (#311), anchored on the
// mock diffs. The server computes the real ones; these only carry the same wire shape.

const status = (viewed: number, skimmed: number, changed: number, unviewed: number) => ({
  viewed,
  skimmed,
  changed,
  unviewed,
  total: viewed + skimmed + changed + unviewed,
});

const groups: PluginGroups = {
  view: 'groups',
  by: ['layer', 'cell'],
  scope: 'Structure layers and cells of the changed entities',
  counts: { files: 3, entities: 9 },
  progress: { files: status(1, 0, 1, 1), entities: status(3, 0, 4, 2) },
  layersTotal: 2,
  layers: [
    {
      id: 'domain',
      label: 'Domain',
      counts: { files: 2, entities: 5 },
      progress: { files: status(1, 0, 0, 1), entities: status(3, 0, 0, 2) },
      cellsShown: 1,
      cellsTotal: 1,
      cells: [
        {
          id: 'domain:tags',
          label: 'Tags',
          counts: { files: 2, entities: 5 },
          progress: { files: status(1, 0, 0, 1), entities: status(3, 0, 0, 2) },
          filesShown: 2,
          filesTotal: 2,
          files: [
            { path: 'src/tags/applyTag.ts', entities: 3, state: 'viewed' },
            { path: 'src/tags/orphans.ts', entities: 2, state: 'unviewed' },
          ],
        },
      ],
    },
    {
      id: 'infrastructure',
      label: 'Infrastructure',
      counts: { files: 1, entities: 4 },
      progress: { files: status(0, 0, 1, 0), entities: status(0, 0, 4, 0) },
      cellsShown: 1,
      cellsTotal: 1,
      cells: [
        {
          id: 'infrastructure:codegraph',
          label: 'Code graph',
          counts: { files: 1, entities: 4 },
          progress: { files: status(0, 0, 1, 0), entities: status(0, 0, 4, 0) },
          filesShown: 1,
          filesTotal: 1,
          files: [{ path: 'src/codegraph/SymbolLinker.ts', entities: 4, state: 'changed' }],
        },
      ],
    },
  ],
};

const linkedTests = {
  view: 'table',
  columns: ['changed entity', 'linked tests', 'viewed', 'nearest test', 'hops', 'edges', 'file'],
  rows: [
    ['applyTag', 'linked tests found', 'viewed', 'applyTag.test', 1, 'resolved', 'src/tags/applyTag.ts'],
    ['SymbolLinker.link', 'linked tests found', 'changed since viewed', 'linker.test', 2, 'approximate', 'src/codegraph/SymbolLinker.ts'],
    ['pruneOrphans', 'none linked: unknown', 'unviewed', null, null, null, 'src/tags/orphans.ts'],
  ],
  scope: '3 hops forward from test code over calls and references; no link means unknown, not untested',
  approximate: true,
  shown: 3,
  total: 14,
  linkedFound: 9,
  noneLinked: 5,
  reviewed: true,
};

/** The answer of `GET /api/analysis/{id}/{result}` for a built-in result with a mock; `null` otherwise. */
export function mockAnalysisResult(path: string): PluginResult | null {
  switch (path) {
    case '/analysis/change-shape/groups':
      return { state: 'ready', data: groups };
    case '/analysis/linked-tests/report':
      return { state: 'ready', data: linkedTests };
    case '/analysis/blast-radius/annotations':
      return { state: 'ready', data: mockAnnotations };
    case '/analysis/ai-review/findings':
      return mockAiReviewResult();
    case '/analysis/review/findings':
      return mockFindingsResult();
    default:
      return null;
  }
}
