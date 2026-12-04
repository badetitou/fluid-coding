import type { ReviewTabCatalog } from '@fluid-coding/contracts';

/** Mock-mode stand-in for `GET /api/review/tabs`: the server's built-in views, no installed ones. */
export const mockReviewTabs: ReviewTabCatalog = {
  tabs: [
    {
      id: 'changes',
      title: 'Changes',
      version: '0.0.0',
      source: 'builtin',
      bound: true,
      renderer: 'changes',
      binding: { source: 'diff' },
    },
    {
      id: 'analysis',
      title: 'Session analysis',
      version: '0.0.0',
      source: 'builtin',
      bound: true,
      renderer: 'session-analysis',
      binding: { source: 'sessions' },
    },
    {
      id: 'structure-matrix',
      title: 'Structure',
      version: '0.0.0',
      source: 'builtin',
      bound: true,
      renderer: 'structure-matrix',
      binding: { analysis: 'structure', result: 'matrix' },
    },
    {
      id: 'structure-graph',
      title: 'Graph',
      version: '0.0.0',
      source: 'builtin',
      bound: true,
      renderer: 'structure-graph',
      binding: { analysis: 'structure', result: 'graph' },
    },
  ],
  errors: [],
};
