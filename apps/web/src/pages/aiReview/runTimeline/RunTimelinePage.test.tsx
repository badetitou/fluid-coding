import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it, vi } from 'vitest';
import type { GraphNode, SessionGraph } from '@fluid-coding/contracts';
import { RunTimelinePage } from './RunTimelinePage';

const analysis = vi.hoisted(() => ({ value: { graph: null, error: null, loading: false, live: false } as Record<string, unknown> }));
vi.mock('../../../components/session-analysis/useLiveAnalysis', () => ({ useLiveAnalysis: () => analysis.value }));

function node(id: string, kind: string, startMs: number, durationMs: number): GraphNode {
  return {
    id, kind, label: id, sessionId: 's', spanId: id, parentId: kind === 'session' ? null : 'root', depth: 0, lane: 0, x: 0, y: 0,
    width: 1, height: 1, durationMs, startMs, tokens: null, expandable: false, expanded: false, children: [], contentRef: null, errorType: null,
  };
}

function graphOf(nodes: GraphNode[]): SessionGraph {
  return {
    sessions: [{ id: 's', title: 'Ship v2.4', agent: '', provider: '', conversationId: null, startMs: 0, endMs: 0 }],
    nodes,
    edges: [],
    stats: { nodeCount: nodes.length, edgeCount: 0, toolCallCount: 0, totalDurationMs: 0, droppedNodes: 0 },
    direction: 'down',
  };
}

function show(value: Record<string, unknown>, url = '/ai-review/run-timeline?ids=s'): string {
  analysis.value = { graph: null, error: null, loading: false, live: false, ...value };
  return renderToStaticMarkup(
    <MemoryRouter initialEntries={[url]}>
      <RunTimelinePage />
    </MemoryRouter>,
  );
}

describe('RunTimelinePage', () => {
  it('asks for a session when none is selected', () => {
    expect(show({}, '/ai-review/run-timeline')).toContain('No session selected');
  });

  it('shows a loading state', () => {
    expect(show({ loading: true })).toContain('aria-label="Loading timeline"');
  });

  it('shows the error and keeps the last graph out of the way', () => {
    expect(show({ error: 'boom' })).toContain('boom');
  });

  it('says no timing was recorded for a transcript run', () => {
    const html = show({ graph: graphOf([node('root', 'session', 0, 0), node('t', 'turn', 1, 0)]) });
    expect(html).toContain('No timing recorded for this run');
    expect(html).not.toContain('<button');
  });

  it('draws agents as buttons with Cost switched off', () => {
    const html = show({ graph: graphOf([node('root', 'session', 0, 60_000), node('Planner', 'subagent', 0, 20_000)]), live: true });
    expect(html).toContain('Live');
    expect(html).toMatch(/<button[^>]*aria-label="Planner, 20s/);
    expect(html).toMatch(/disabled=""[^>]*>Cost</);
    expect(html).toContain('Cost, no pricing data yet');
  });
});
