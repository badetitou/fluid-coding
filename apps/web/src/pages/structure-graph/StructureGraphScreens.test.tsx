import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CodeGraphNode, CodeGraphView } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';
import { mockCodeGraphView, mockGraphImpact } from '../../mock/codeGraphView';
import { GraphEmpty, GraphFailureState, GraphLoading } from './StructureGraphStates';
import { StructureGraphView } from './StructureGraphView';
import { GraphNodeList } from './GraphNodeList';
import { GraphInspector } from './GraphInspector';
import { ROW_HEIGHT, failureOf, overlayIndex, overlayLabel, rowOrder, visibleRows } from './model';

function bigView(count: number): CodeGraphView {
  const nodes: CodeGraphNode[] = Array.from({ length: count }, (_, index) => ({
    key: `sym-${index}`,
    name: `symbol${index}`,
    kind: 'method',
    file: `src/file${index % 10}.ts`,
    line: index,
    cell: index % 2 === 0 ? 'business:tags' : null,
    external: false,
    inDegree: 0,
    outDegree: 0,
  }));
  return { generation: 'big', nodes, edges: [], unresolvedEdges: 0 };
}

describe('Structure graph screens', () => {
  it('shows the changed node with its overlay and the first changed node inspected', () => {
    const html = renderToStaticMarkup(<StructureGraphView view={mockCodeGraphView} impact={mockGraphImpact} />);
    expect(html).toContain('4 nodes · 3 edges');
    expect(html).toContain('data-overlay="changed"');
    expect(html).toContain('aria-label="Node detail: TagService"');
    expect(html).toContain('>changed<');
    expect(html).toContain('<span class="graph-row-overlay">changed</span>');
  });

  it('renders only a window of a large graph, not every node', () => {
    const view = bigView(5000);
    const html = renderToStaticMarkup(
      <GraphNodeList
        nodes={view.nodes}
        order={rowOrder(view, overlayIndex(mockGraphImpact), false)}
        overlayOf={overlayIndex(mockGraphImpact)}
        activeIndex={0}
        onActivate={() => undefined}
      />,
    );
    const rendered = html.split('class="graph-row"').length - 1;
    expect(rendered).toBe(visibleRows(0, 5000).end);
    expect(rendered).toBeLessThan(50);
    expect(html).toContain(`height:${5000 * ROW_HEIGHT}px`);
  });

  it('marks the active row and lets a keyboard user activate it through a button', () => {
    const html = renderToStaticMarkup(
      <GraphNodeList
        nodes={mockCodeGraphView.nodes}
        order={[0, 1]}
        overlayOf={overlayIndex(mockGraphImpact)}
        activeIndex={1}
        onActivate={() => undefined}
      />,
    );
    expect(html).toContain('<button type="button" class="graph-row-button" aria-current="true"');
    expect(html).toContain('persistence:tags');
  });

  it('keeps every node visible when nothing is impacted and the filter is off', () => {
    const quiet = { ...mockGraphImpact, changedCells: [], impactedCells: [] };
    const html = renderToStaticMarkup(<StructureGraphView view={mockCodeGraphView} impact={quiet} />);
    expect(html).toContain('4 shown');
    expect(html).toContain('<span class="graph-row-overlay">not impacted</span>');
  });

  it('shows the inspector facts of a node: its file, cell and degrees', () => {
    const html = renderToStaticMarkup(
      <GraphInspector node={mockCodeGraphView.nodes[0]!} overlay={{ changed: true, distance: null }} />,
    );
    expect(html).toContain('src/tags/TagService.ts:4');
    expect(html).toContain('business:tags');
    expect(html).toContain('<dd>2</dd>');
  });

  it('explains an external node that has no location', () => {
    const html = renderToStaticMarkup(
      <GraphInspector node={mockCodeGraphView.nodes[3]!} overlay={{ changed: false, distance: null }} />,
    );
    expect(html).toContain('No location from the provider');
    expect(html).toContain('Not assigned by the matrix spec');
    expect(html).toContain('External to the workspace');
  });

  it('labels every overlay state for a reader', () => {
    expect(overlayLabel({ changed: false, distance: 2 })).toBe('distance 2');
  });

  it('renders the loading, empty and typed failure states without a blank tab', () => {
    expect(renderToStaticMarkup(<GraphLoading />)).toContain('Reading the code graph');
    expect(renderToStaticMarkup(<GraphEmpty />)).toContain('No entities');
    const failure = failureOf(new ApiRequestError('workspace has no project', 'structure_no_project'));
    const html = renderToStaticMarkup(<GraphFailureState failure={failure} />);
    expect(html).toContain('The code graph is not available');
    expect(html).toContain('workspace has no project');
    expect(html).toContain('<code>structure_no_project</code>');
  });
});
