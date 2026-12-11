import { describe, expect, it } from 'vitest';
import { coverageNote, graphCoverage } from './showAllModel';

const base = { totalNodes: 12000, totalEdges: 30000 };

describe('graph coverage', () => {
  it('is all when the project chose every node, whatever the cap would have cut', () => {
    expect(graphCoverage({ showAllNodes: true, capped: false })).toBe('all');
  });

  it('is capped when the default cap cut a list, and complete when nothing was cut', () => {
    expect(graphCoverage({ showAllNodes: false, capped: true })).toBe('capped');
    expect(graphCoverage({ showAllNodes: false, capped: false })).toBe('complete');
  });
});

describe('coverage note', () => {
  it('keeps the capped notice with the server totals when the cap cut the graph', () => {
    expect(coverageNote({ ...base, showAllNodes: false, capped: true })).toBe(
      ' (capped: the server holds 12,000 entities and 30,000 edges)',
    );
  });

  it('says all nodes are shown when the choice is on, and adds nothing when complete', () => {
    expect(coverageNote({ ...base, showAllNodes: true, capped: false })).toBe(' · all nodes shown, no cap');
    expect(coverageNote({ ...base, showAllNodes: false, capped: false })).toBe('');
  });
});
