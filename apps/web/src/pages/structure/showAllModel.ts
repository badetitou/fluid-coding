import type { Graph } from './graphModel';

/** What one graph answer drew: every node (the project chose it), a cut graph (the default cap), or all of it. */
export type Coverage = 'all' | 'capped' | 'complete';

export function graphCoverage(graph: Pick<Graph, 'showAllNodes' | 'capped'>): Coverage {
  if (graph.showAllNodes) return 'all';
  return graph.capped ? 'capped' : 'complete';
}

/** The text after the summary line: the cap's notice, or a note that every node is drawn. */
export function coverageNote(
  graph: Pick<Graph, 'totalNodes' | 'totalEdges' | 'showAllNodes' | 'capped'>,
): string {
  switch (graphCoverage(graph)) {
    case 'all':
      return ' · all nodes shown, no cap';
    case 'capped':
      return ` (capped: the server holds ${graph.totalNodes.toLocaleString('en')} entities and ${graph.totalEdges.toLocaleString('en')} edges)`;
    case 'complete':
      return '';
  }
}
