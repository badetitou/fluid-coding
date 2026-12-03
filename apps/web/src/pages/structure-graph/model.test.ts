import { describe, expect, it } from 'vitest';
import type { CodeGraphNode, CodeGraphView, Impact } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';
import { mockCodeGraphView, mockGraphImpact } from '../../mock/codeGraphView';
import {
  ROW_HEIGHT,
  VIEWPORT_HEIGHT,
  failureOf,
  locationOf,
  overlayIndex,
  overlayLabel,
  rowOrder,
  visibleRows,
} from './model';

const impact: Impact = mockGraphImpact;

function nodeAt(overrides: Partial<CodeGraphNode>): CodeGraphNode {
  return {
    key: 'k',
    name: 'n',
    kind: 'class',
    file: null,
    line: null,
    cell: null,
    external: false,
    inDegree: 0,
    outDegree: 0,
    ...overrides,
  };
}

describe('overlay of the impact on the graph', () => {
  const overlayOf = overlayIndex(impact);

  it('marks a node in a changed cell as changed, with no distance', () => {
    expect(overlayOf('business:tags')).toEqual({ changed: true, distance: null });
  });

  it('gives an impacted cell its distance from the change', () => {
    expect(overlayOf('entry:workspace')).toEqual({ changed: false, distance: 1 });
  });

  it('leaves a node outside the impact, or with no cell, not impacted', () => {
    expect(overlayOf('entry:billing')).toEqual({ changed: false, distance: null });
    expect(overlayOf(null)).toEqual({ changed: false, distance: null });
  });

  it('labels the overlay for a reader', () => {
    expect(overlayLabel({ changed: true, distance: null })).toBe('changed');
    expect(overlayLabel({ changed: false, distance: 2 })).toBe('distance 2');
    expect(overlayLabel({ changed: false, distance: null })).toBe('not impacted');
  });
});

describe('row order', () => {
  const overlayOf = overlayIndex(impact);

  it('puts changed nodes first, then impacted by distance, then the rest in graph order', () => {
    // mock nodes: 0 business:tags (changed), 1 persistence:tags (distance 1), 2 entry:workspace
    // (distance 1), 3 no cell (not impacted)
    expect(rowOrder(mockCodeGraphView, overlayOf, false)).toEqual([0, 1, 2, 3]);
  });

  it('keeps only changed and impacted nodes when asked', () => {
    expect(rowOrder(mockCodeGraphView, overlayOf, true)).toEqual([0, 1, 2]);
  });

  it('orders a farther impacted node after a nearer one whatever its graph position', () => {
    const view: CodeGraphView = {
      ...mockCodeGraphView,
      nodes: [
        nodeAt({ cell: 'far:cell' }),
        nodeAt({ cell: 'entry:workspace' }),
        nodeAt({ cell: 'business:tags' }),
      ],
    };
    const far: Impact = {
      ...impact,
      impactedCells: [
        { id: 'far:cell', distance: 3 },
        { id: 'entry:workspace', distance: 1 },
      ],
    };
    expect(rowOrder(view, overlayIndex(far), false)).toEqual([2, 1, 0]);
  });

  it('is empty when nothing is impacted and only impacted rows are asked for', () => {
    const quiet: Impact = { ...impact, changedCells: [], impactedCells: [] };
    expect(rowOrder(mockCodeGraphView, overlayIndex(quiet), true)).toEqual([]);
  });
});

describe('visible rows', () => {
  it('renders the viewport plus a margin, not every row', () => {
    const { start, end } = visibleRows(0, 5000);
    expect(start).toBe(0);
    expect(end).toBe(Math.ceil(VIEWPORT_HEIGHT / ROW_HEIGHT) + 8);
    expect(end).toBeLessThan(100);
  });

  it('moves the window with the scroll position and stays inside the list', () => {
    const { start, end } = visibleRows(ROW_HEIGHT * 1000, 1010);
    expect(start).toBe(992);
    expect(end).toBe(1010);
  });

  it('returns an empty window for an empty list', () => {
    expect(visibleRows(0, 0)).toEqual({ start: 0, end: 0 });
  });
});

describe('locations and failures', () => {
  it('shows file and line, the file alone, or nothing', () => {
    expect(locationOf(nodeAt({ file: 'src/a.ts', line: 7 }))).toBe('src/a.ts:7');
    expect(locationOf(nodeAt({ file: 'src/a.ts', line: null }))).toBe('src/a.ts');
    expect(locationOf(nodeAt({}))).toBeNull();
  });

  it('keeps the server code of a refused load', () => {
    expect(failureOf(new ApiRequestError('no project', 'structure_no_project'))).toEqual({
      code: 'structure_no_project',
      message: 'no project',
    });
  });

  it('reports a plain error without a code', () => {
    expect(failureOf(new Error('network down'))).toEqual({ code: null, message: 'network down' });
  });
});
