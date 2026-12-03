import type { ReviewTabCatalog } from '@fluid-coding/contracts';

/** Mock-mode stand-in for `GET /api/review/tabs`: the server's built-in tabs, no project plugins. */
export const mockReviewTabs: ReviewTabCatalog = {
  tabs: [
    { id: 'changes', version: '0.0.0', title: 'Changes', kind: 'changes', capabilities: ['diff:read'], source: 'builtin' },
    {
      id: 'analysis',
      version: '0.0.0',
      title: 'Session analysis',
      kind: 'session-analysis',
      capabilities: ['sessions:read'],
      source: 'builtin',
    },
    {
      id: 'structure',
      version: '0.0.0',
      title: 'Structure',
      kind: 'structure-matrix',
      capabilities: ['structure:read'],
      source: 'builtin',
    },
    {
      id: 'graph',
      version: '0.0.0',
      title: 'Graph',
      kind: 'structure-graph',
      capabilities: ['structure:read'],
      source: 'builtin',
    },
  ],
  errors: [],
};
