import type { StructureMatrix } from '@fluid-coding/contracts';

/** Mock-mode stand-in for `GET /api/structure/matrix`: a small matrix with two layers' worth of edges. */
export const mockStructureMatrix: StructureMatrix = {
  project: 'fluid-sample',
  language: 'java',
  layers: [
    { id: 'entry', label: 'Entry', order: 0 },
    { id: 'business', label: 'Business', order: 1 },
    { id: 'persistence', label: 'Persistence', order: 2 },
  ],
  domains: ['account', 'billing'],
  cells: [
    { id: 'entry:account', layer: 'entry', domain: 'account', files: 1, symbols: 1 },
    { id: 'business:account', layer: 'business', domain: 'account', files: 1, symbols: 2 },
    { id: 'business:billing', layer: 'business', domain: 'billing', files: 1, symbols: 1 },
    { id: 'persistence:account', layer: 'persistence', domain: 'account', files: 1, symbols: 1 },
  ],
  edges: [
    { from: 0, targets: [[1, 1]] },
    { from: 1, targets: [[3, 2]] },
  ],
  stats: { files: 4, symbols: 5, edges: 2, elapsed_ms: 0 },
};
