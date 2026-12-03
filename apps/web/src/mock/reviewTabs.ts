import type { ReviewTabCatalog } from '@fluid-coding/contracts';

/** Mock-mode stand-in for `GET /api/review/tabs`: the server's built-in tabs, no project plugins. */
export const mockReviewTabs: ReviewTabCatalog = {
  tabs: [
    { id: 'changes', version: '0.0.0', title: 'Changes', kind: 'changes', capabilities: ['diff:read'], source: 'builtin' },
    {
      id: 'structure',
      version: '0.0.0',
      title: 'Structure',
      kind: 'structure',
      capabilities: ['model:analysis', 'diff:read'],
      source: 'builtin',
    },
    {
      id: 'structure-graph',
      version: '0.0.0',
      title: 'Structure graph',
      kind: 'structure-graph',
      capabilities: ['model:analysis'],
      source: 'builtin',
    },
    {
      id: 'analysis',
      version: '0.0.0',
      title: 'Session analysis',
      kind: 'session-analysis',
      capabilities: ['sessions:read'],
      source: 'builtin',
    },
  ],
  errors: [],
};
