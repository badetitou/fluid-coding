import { describe, expect, it } from 'vitest';
import type { GraphNode, SessionGraph } from '@fluid-coding/contracts';
import type { TraceFlowNode } from './flowTypes';
import {
  animationPlan,
  diffGraph,
  graphSignature,
  MAX_ANIMATED,
  MAX_IDLE_POLLS,
  mergeNodes,
  nextIdleCount,
  shouldPoll,
  summarizeAdded,
} from './liveGraph';

const gnode = (id: string): GraphNode => ({
  id, kind: 'turn', label: id, sessionId: 's', spanId: id, parentId: null, depth: 0, lane: 0,
  x: 0, y: 0, width: 10, height: 10, durationMs: 1, tokens: null, expandable: false,
  expanded: false, children: [], contentRef: null, errorType: null,
});
const graph = (ids: string[], duration = 0): SessionGraph => ({
  sessions: [],
  nodes: ids.map(gnode),
  edges: [],
  stats: { nodeCount: ids.length, edgeCount: 0, toolCallCount: 0, totalDurationMs: duration, droppedNodes: 0 },
});
const fnode = (id: string, x: number, label = id): TraceFlowNode =>
  ({ id, type: 'trace', position: { x, y: 0 }, data: { label } }) as unknown as TraceFlowNode;

describe('diffGraph', () => {
  it('reports added, removed and the newest id', () => {
    const diff = diffGraph(new Set(['a', 'b']), graph(['b', 'c', 'd']));
    expect(diff).toEqual({ added: ['c', 'd'], removed: ['a'], newest: 'd' });
  });
  it('has no newest when nothing was added', () => {
    expect(diffGraph(new Set(['a']), graph(['a'])).newest).toBeNull();
  });
});

describe('idle polling', () => {
  it('counts unchanged polls and resets on change', () => {
    expect(nextIdleCount(3, graph(['a']), graph(['a']))).toBe(4);
    expect(nextIdleCount(3, graph(['a']), graph(['a'], 5))).toBe(0);
    expect(nextIdleCount(3, null, graph(['a']))).toBe(0);
    expect(graphSignature(graph(['a']))).toBe('1:0:0:0');
  });
  it('stops after the idle limit', () => {
    expect(shouldPoll(MAX_IDLE_POLLS - 1)).toBe(true);
    expect(shouldPoll(MAX_IDLE_POLLS)).toBe(false);
  });
});

describe('mergeNodes', () => {
  it('keeps dragged positions, updates data, and takes laid-out x for new nodes', () => {
    const merged = mergeNodes([fnode('a', 500)], [fnode('a', 0, 'renamed'), fnode('b', 40)]);
    expect(merged[0]?.position.x).toBe(500);
    expect(merged[0]?.data.label).toBe('renamed');
    expect(merged[1]?.position.x).toBe(40);
  });
  it('drops removed nodes', () => {
    expect(mergeNodes([fnode('a', 1), fnode('b', 2)], [fnode('b', 9)]).map((n) => n.id)).toEqual(['b']);
  });
});

describe('animationPlan', () => {
  it('rings the newest and pops the rest', () => {
    const plan = animationPlan(['a', 'b'], 'b', 30);
    expect(plan.get('a')).toBe('pop');
    expect(plan.get('b')).toBe('ring');
  });
  it('caps animated nodes and keeps the newest ones', () => {
    const ids = Array.from({ length: 100 }, (_, i) => `n${i}`);
    const plan = animationPlan(ids, 'n99', 100);
    expect(plan.size).toBe(MAX_ANIMATED);
    expect(plan.get('n99')).toBe('ring');
    expect(plan.has('n0')).toBe(false);
    expect(animationPlan(ids, 'n99', 0).size).toBe(0);
  });
});

describe('summarizeAdded', () => {
  it('pluralises', () => {
    expect(summarizeAdded(0)).toBe('');
    expect(summarizeAdded(1)).toBe('1 new node');
    expect(summarizeAdded(3)).toBe('3 new nodes');
  });
});
