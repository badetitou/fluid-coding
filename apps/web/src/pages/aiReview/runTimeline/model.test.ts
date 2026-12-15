import { describe, expect, it } from 'vitest';
import type { GraphNode, SessionGraph } from '@fluid-coding/contracts';
import { axisTicks, buildTimeline, formatClock, formatTokens, matchesQuery, runTitle } from './model';

function node(id: string, kind: string, startMs: number, durationMs: number, extra: Partial<GraphNode> = {}): GraphNode {
  return {
    id, kind, label: id, sessionId: 's', spanId: id, parentId: null, depth: 0, lane: 0, x: 0, y: 0, width: 1, height: 1,
    durationMs, startMs, tokens: null, expandable: false, expanded: false, children: [], contentRef: null, errorType: null,
    ...extra,
  };
}

function graph(nodes: GraphNode[], endMs = 0): SessionGraph {
  return {
    sessions: [{ id: 's', title: 'Ship v2.4', agent: '', provider: '', conversationId: null, startMs: 1000, endMs }],
    nodes,
    edges: [],
    stats: { nodeCount: nodes.length, edgeCount: 0, toolCallCount: 0, totalDurationMs: 0, droppedNodes: 0 },
    direction: 'down',
  };
}

const usage = (input: number) => ({ input, output: 0, cacheRead: 0, cacheWrite: 0, reasoningOutput: 0 });

const run = graph(
  [
    node('root', 'session', 1000, 60_000),
    node('plan', 'subagent', 1000, 20_000, { parentId: 'root' }),
    node('code', 'subagent', 1000, 40_000, { parentId: 'root' }),
    node('fix', 'subagent', 31_000, 10_000, { parentId: 'code' }),
    node('call', 'turn', 5000, 2000, { parentId: 'plan', tokens: usage(500) }),
    node('call2', 'turn', 6000, 2000, { parentId: 'plan', tokens: usage(250), errorType: 'timeout' }),
    node('hidden', 'tool', 6000, 1, { parentId: 'plan' }),
  ],
  61_000,
);

describe('buildTimeline', () => {
  it('puts each agent one row under its parent and bumps overlapping siblings', () => {
    const { bars } = buildTimeline(run, { zoomId: null, query: '' });
    const top = (id: string) => bars.find((bar) => bar.id === id)?.top;
    expect(top('root')).toBe(0);
    expect(top('plan')).toBeGreaterThan(top('root') ?? 0);
    expect(top('code')).toBeGreaterThan(top('plan') ?? 0);
    expect(top('fix')).toBeGreaterThan(top('code') ?? 0);
  });

  it('stretches a session bar over its children when the recorded wall time is shorter', () => {
    const short = graph([node('root', 'session', 1000, 0), node('turn', 'turn', 1000, 40_000, { parentId: 'root' })], 11_000);
    const { bars, totalMs } = buildTimeline(short, { zoomId: null, query: '' });
    expect(totalMs).toBe(40_000);
    expect(bars.find((bar) => bar.id === 'root')?.width).toBe(100);
  });
  it('positions bars as percent of the run and drops tool rows', () => {
    const { bars, totalMs } = buildTimeline(run, { zoomId: null, query: '' });
    expect(totalMs).toBe(60_000);
    const code = bars.find((bar) => bar.id === 'code');
    expect(code?.left).toBe(0);
    expect(code?.width).toBeCloseTo(66.67, 1);
    expect(bars.some((bar) => bar.id === 'hidden')).toBe(false);
  });

  it('stacks overlapping calls in sub-lanes under their agent', () => {
    const { bars } = buildTimeline(run, { zoomId: null, query: '' });
    const first = bars.find((bar) => bar.id === 'call');
    const second = bars.find((bar) => bar.id === 'call2');
    expect(second?.top).toBeGreaterThan(first?.top ?? 0);
    expect(second?.error).toBe(true);
  });

  it('zooms to a bar and drops what falls outside', () => {
    const layout = buildTimeline(run, { zoomId: 'fix', query: '' });
    expect(layout.domain.from).toBeGreaterThan(29_000);
    expect(layout.bars.find((bar) => bar.id === 'fix')?.width).toBeGreaterThan(90);
    expect(layout.bars.some((bar) => bar.id === 'call')).toBe(false);
  });

  it('marks non-matching bars when searching', () => {
    const { bars } = buildTimeline(run, { zoomId: null, query: 'FIX' });
    expect(bars.filter((bar) => bar.match).map((bar) => bar.id)).toEqual(['fix']);
  });

  it('sums call tokens only', () => {
    expect(buildTimeline(run, { zoomId: null, query: '' }).totalTokens).toBe(750);
  });

  it('has timing when only a tool batch carries a duration', () => {
    const only = graph([node('root', 'session', 1000, 0), node('batch', 'toolBatch', 1000, 5_000, { parentId: 'root' })], 6_000);
    expect(buildTimeline(only, { zoomId: null, query: '' }).noTiming).toBe(false);
  });
  it('reports no timing when every duration is zero', () => {
    const flat = graph([node('root', 'session', 0, 0), node('turn', 'turn', 1, 0, { parentId: 'root' })]);
    const layout = buildTimeline(flat, { zoomId: null, query: '' });
    expect(layout.noTiming).toBe(true);
    expect(layout.bars).toEqual([]);
  });

  it('is empty for a graph without nodes', () => {
    const layout = buildTimeline(graph([]), { zoomId: null, query: '' });
    expect(layout.noTiming).toBe(false);
    expect(layout.bars).toEqual([]);
  });
});

describe('formatting and scale', () => {
  it('formats clock labels', () => {
    expect([0, 30_000, 60_000, 90_000].map(formatClock)).toEqual(['0', '30s', '1m', '1m 30s']);
  });
  it('formats tokens', () => {
    expect([950, 145_600, 2_500_000].map(formatTokens)).toEqual(['950', '145.6K', '2.5M']);
  });
  it('picks a step that keeps the axis readable', () => {
    const ticks = axisTicks({ from: 0, to: 113_000 });
    expect(ticks.map((tick) => tick.label)).toEqual(['0', '30s', '1m', '1m 30s']);
    expect(ticks[1]?.left).toBeCloseTo(26.55, 1);
  });
  it('matches case-insensitively and an empty query matches all', () => {
    expect(matchesQuery('Test Runner', 'runner')).toBe(true);
    expect(matchesQuery('Planner', '')).toBe(true);
    expect(matchesQuery('Planner', 'x')).toBe(false);
  });
  it('titles the run by its first session', () => {
    expect(runTitle(run)).toBe('Ship v2.4');
  });
});
