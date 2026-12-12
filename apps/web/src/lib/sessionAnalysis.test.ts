import { describe, expect, it } from 'vitest';
import type { GraphNode, SessionGraph } from '@fluid-coding/contracts';
import {
  analysisParams,
  edgePaint,
  focusNode,
  parseAnalysisQuery,
  setDirection,
  TOOL_Z_INDEX,
  toFlowGraph,
  toggleExpand,
} from './sessionAnalysis';
import { analysisHref } from './analysisUrl';

const node = (id: string, extra: Partial<GraphNode> = {}): GraphNode => ({
  id,
  kind: 'turn',
  label: id,
  sessionId: 'session-1',
  spanId: `span-${id}`,
  parentId: null,
  depth: 0,
  lane: 0,
  x: 10,
  y: 20,
  width: 180,
  height: 64,
  durationMs: 100,
  startMs: 0,
  tokens: null,
  expandable: false,
  expanded: false,
  children: [],
  contentRef: null,
  errorType: null,
  ...extra,
});

const graphWithChildren = (expanded: boolean): SessionGraph => ({
  sessions: [],
  nodes: [
    node('root', {
      kind: 'session',
      expandable: true,
      expanded,
      label: 'Root session',
      children: ['batch'],
    }),
    node('batch', {
      kind: 'subagent',
      parentId: 'root',
      children: ['child'],
      expandable: true,
      expanded: true,
      x: 210,
      y: 40,
      label: 'Subagent',
    }),
    node('child', { parentId: 'batch', kind: 'tool', x: 240, y: 110 }),
    node('orphan', { kind: 'tool', x: 400, y: 20 }),
  ],
  edges: [
    {
      id: 'e1',
      source: 'root',
      target: 'batch',
      callCount: 3,
      totalDurationMs: 300,
      avgDurationMs: 100,
      errorCount: 0,
      intensity: 0.75,
      label: 'batch',
      toolNames: ['read', 'grep'],
    },
    {
      id: 'e2',
      source: 'root',
      target: 'hidden-child',
      callCount: 1,
      totalDurationMs: 10,
      avgDurationMs: 10,
      errorCount: 0,
      intensity: 0.1,
      label: 'gone',
      toolNames: [],
    },
  ],
  stats: { nodeCount: 4, edgeCount: 2, toolCallCount: 3, totalDurationMs: 400, droppedNodes: 0 },
  direction: 'down',
});

describe('analysis URL state', () => {
  it('parses, deduplicates and caps comma-separated ids, dropping unsafe values', () => {
    const query = parseAnalysisQuery(
      new URLSearchParams('ids=s1,s1,s2,<script>,s3&expand=span-1&selected=node-2'),
    );
    expect(query).toEqual({
      ids: ['s1', 's2', 's3'],
      parent: '',
      expand: ['span-1'],
      selected: 'node-2',
      direction: 'down',
    });
  });

  it('keeps the layout direction in the URL only when it is not the default', () => {
    const right = parseAnalysisQuery(new URLSearchParams('ids=s1&layout=right'));
    expect(right.direction).toBe('right');
    expect(analysisParams(right).toString()).toBe('ids=s1&layout=right');
    expect(parseAnalysisQuery(new URLSearchParams('ids=s1&layout=sideways')).direction).toBe('down');
    expect(analysisParams(setDirection(right, 'down')).toString()).toBe('ids=s1');
  });

  it('caps ids at the frozen server limit', () => {
    const ids = Array.from({ length: 25 }, (_, index) => `s${index}`);
    expect(parseAnalysisQuery(new URLSearchParams({ ids: ids.join(',') })).ids).toHaveLength(20);
  });

  it('toggles expand and focus without losing the selection', () => {
    const base = parseAnalysisQuery(new URLSearchParams('ids=s1&selected=node-1'));
    const expanded = toggleExpand(base, 'span-1');
    expect(expanded.expand).toEqual(['span-1']);
    expect(toggleExpand(expanded, 'span-1').expand).toEqual([]);
    expect(focusNode(expanded, 'node-2').selected).toBe('node-2');
    const focused = focusNode(expanded, null);
    expect(analysisParams(focused).toString()).toBe('ids=s1&expand=span-1');
    expect(analysisHref(focused.ids)).toBe('/analysis?ids=s1');
  });
});

describe('edge intensity', () => {
  it('encodes intensity in both stroke width and colour mix', () => {
    const low = edgePaint(0.1, 0);
    const high = edgePaint(0.9, 0);
    expect(high.strokeWidth).toBeGreaterThan(low.strokeWidth);
    expect(high.stroke).toContain('var(--teal)');
    expect(high.stroke).not.toBe(low.stroke);
    expect(edgePaint(4, 0).strokeWidth).toBe(edgePaint(1, 0).strokeWidth);
  });

  it('uses the error token for failing batches', () => {
    expect(edgePaint(0.5, 2).stroke).toBe('var(--red)');
  });
});

describe('graph to React Flow mapping', () => {
  it('hides children of a collapsed parent and restores them when expanded', () => {
    expect(toFlowGraph(graphWithChildren(false)).nodes.map((item) => item.id)).toEqual([
      'root',
      'orphan',
    ]);
    expect(toFlowGraph(graphWithChildren(true)).nodes.map((item) => item.id)).toEqual([
      'root',
      'batch',
      'child',
      'orphan',
    ]);
  });

  it('nests subagent children with relative coordinates and a session breadcrumb', () => {
    const { nodes, edges } = toFlowGraph(graphWithChildren(true));
    const batch = nodes.find((item) => item.id === 'batch');
    const child = nodes.find((item) => item.id === 'child');
    expect(batch?.type).toBe('subagent');
    expect(child?.parentId).toBe('batch');
    expect(child?.position).toEqual({ x: 30, y: 70 });
    expect(batch?.data.breadcrumb).toEqual([{ id: 'root', label: 'Root session' }]);
    expect(edges).toHaveLength(1);
    expect(edges[0]?.type).toBe('toolBatch');
    expect(edges[0]?.data?.expandSpanId).toBeNull();
  });

  it('holds a sub-agent turn and its batch in the sub-agent box', () => {
    const graph: SessionGraph = {
      ...graphWithChildren(true),
      nodes: [
        node('group', { kind: 'subagent', x: 100, y: 100, children: ['inner'] }),
        node('inner', { parentId: 'group', x: 116, y: 196, children: ['batch'] }),
        node('batch', { kind: 'toolBatch', parentId: 'inner', x: 116, y: 300, expandable: true }),
      ],
      edges: [],
    };
    const { nodes } = toFlowGraph(graph);
    const batch = nodes.find((item) => item.id === 'batch');
    expect(batch?.parentId).toBe('group');
    expect(batch?.extent).toBe('parent');
    expect(batch?.position).toEqual({ x: 16, y: 200 });
    expect(nodes.map((item) => item.id)).toEqual(['group', 'inner', 'batch']);
  });

  it('keeps tool rows inside their open batch and links a node to its parent', () => {
    const graph: SessionGraph = {
      ...graphWithChildren(true),
      nodes: [
        node('turn', { x: 0, y: 0, children: ['batch'] }),
        node('batch', {
          kind: 'toolBatch',
          parentId: 'turn',
          children: ['row'],
          expandable: true,
          expanded: true,
          x: 100,
          y: 200,
        }),
        node('row', { kind: 'tool', parentId: 'batch', x: 124, y: 264 }),
      ],
      edges: [
        {
          id: 'calls',
          source: 'turn',
          target: 'batch',
          callCount: 3,
          totalDurationMs: 30,
          avgDurationMs: 10,
          errorCount: 0,
          intensity: 0.4,
          label: '3 tool calls',
          toolNames: ['read'],
        },
        {
          id: 'link',
          source: 'root',
          target: 'turn',
          callCount: 0,
          totalDurationMs: 0,
          avgDurationMs: 0,
          errorCount: 0,
          intensity: 0,
          label: '',
          toolNames: [],
        },
      ],
    };
    const { nodes, edges } = toFlowGraph({
      ...graph,
      nodes: [node('root', { kind: 'session', children: ['turn'] }), ...graph.nodes],
    });
    const row = nodes.find((item) => item.id === 'row');
    expect(row?.parentId).toBe('batch');
    expect(row?.extent).toBe('parent');
    expect(row?.position).toEqual({ x: 24, y: 64 });
    expect(nodes.find((item) => item.id === 'batch')?.parentId).toBeUndefined();
    const calls = edges.find((edge) => edge.id === 'calls');
    expect(calls?.type).toBe('toolBatch');
    expect(calls?.data?.expandSpanId).toBe('span-batch');
    const link = edges.find((edge) => edge.id === 'link');
    expect(link?.type).toBe('smoothstep');
    expect(link?.label).toBeUndefined();
  });

  it('draws the tool rows of an expanded batch above the batch inside a subagent', () => {
    const graph: SessionGraph = {
      ...graphWithChildren(true),
      nodes: [
        node('group', { kind: 'subagent', children: ['batch'], expandable: true, expanded: true }),
        node('batch', {
          kind: 'toolBatch',
          parentId: 'group',
          children: ['row'],
          expandable: true,
          expanded: true,
        }),
        node('row', { kind: 'tool', parentId: 'batch' }),
      ],
      edges: [],
    };
    const { nodes } = toFlowGraph(graph);
    expect(nodes.find((item) => item.id === 'batch')?.parentId).toBe('group');
    expect(nodes.find((item) => item.id === 'row')?.zIndex).toBe(TOOL_Z_INDEX);
    expect(nodes.find((item) => item.id === 'batch')?.zIndex).toBeUndefined();
  });
});

describe('edge handles follow the layout direction', () => {
  it('leaves at the bottom going down and at the right going right', () => {
    const down = toFlowGraph(graphWithChildren(true)).nodes[0];
    expect([down?.sourcePosition, down?.targetPosition]).toEqual(['bottom', 'top']);
    const right = toFlowGraph({ ...graphWithChildren(true), direction: 'right' }).nodes[0];
    expect([right?.sourcePosition, right?.targetPosition]).toEqual(['right', 'left']);
  });
});
