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
    ...(
      [
        ['change-shape-groups', 'Change shape', 'change-shape', 'groups'],
        ['linked-tests-report', 'Linked tests', 'linked-tests', 'report'],
        ['blast-radius-annotations', 'Blast radius', 'blast-radius', 'annotations'],
        // Mock only: a stand-in for an installed review plugin that answers `findings` all at once.
        ['review-findings', 'Findings', 'review', 'findings'],
      ] as const
    ).map(([id, title, analysis, result]) => ({
      id,
      title,
      version: '0.0.0',
      source: 'builtin' as const,
      bound: true,
      renderer: 'plugin-result' as const,
      binding: { analysis, result },
    })),
    // The AI review runs only when the reviewer asks (#319): its tab shows an idle state first.
    {
      id: 'ai-review-findings',
      title: 'AI review',
      version: '0.0.0',
      source: 'builtin',
      bound: true,
      onDemand: true,
      renderer: 'plugin-result',
      binding: { analysis: 'ai-review', result: 'findings' },
    },
  ],
  errors: [],
};
