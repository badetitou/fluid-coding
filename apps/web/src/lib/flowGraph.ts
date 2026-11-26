import type { GraphNode, SessionGraph, TokenUsage } from '@fluid-coding/contracts';
import type { Edge, Node } from '@xyflow/react';

/** Maps the server-built graph to React Flow nodes/edges without recomputing semantics. */

export type TraceKind =
  | 'session'
  | 'turn'
  | 'toolBatch'
  | 'tool'
  | 'subagent'
  | 'exception'
  | 'message';

export interface TraceCrumb {
  id: string;
  label: string;
}

export interface TraceNodeData extends Record<string, unknown> {
  kind: TraceKind;
  label: string;
  sessionId: string;
  spanId: string | null;
  parentId: string | null;
  depth: number;
  durationMs: number;
  tokens: TokenUsage | null;
  expandable: boolean;
  expanded: boolean;
  childCount: number;
  contentRef: string | null;
  errorType: string | null;
  excerpt: string;
  breadcrumb: TraceCrumb[];
}

export interface TraceEdgeData extends Record<string, unknown> {
  callCount: number;
  totalDurationMs: number;
  avgDurationMs: number;
  errorCount: number;
  intensity: number;
  label: string;
  toolNames: string[];
  expandSpanId: string | null;
}

export type TraceFlowNode = Node<TraceNodeData, 'trace' | 'subagent'>;
export type TraceFlowEdge = Edge<TraceEdgeData, 'toolBatch' | 'smoothstep'>;

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`;
  return `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`;
}

export function clipExcerpt(text: string, max = 112): string {
  return text.length <= max ? text : `${text.slice(0, max - 1)}…`;
}

/** CSS variables only: the theme owns the palette, the call intensity owns the mix. */
export function edgePaint(intensity: number, errorCount: number): {
  stroke: string;
  strokeWidth: number;
} {
  const level = Number.isFinite(intensity) ? Math.min(1, Math.max(0, intensity)) : 0;
  const percent = Math.round(18 + level * 82);
  return {
    stroke:
      errorCount > 0 ? 'var(--red)' : `color-mix(in srgb, var(--teal) ${percent}%, var(--line))`,
    strokeWidth: Number((1 + level * 3).toFixed(2)),
  };
}

function hiddenNodeIds(nodes: readonly GraphNode[]): Set<string> {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const hidden = new Set<string>();
  for (const node of nodes) {
    if (!node.expandable || node.expanded) continue;
    const queue = [...node.children];
    const seen = new Set<string>();
    for (let index = 0; index < queue.length; index += 1) {
      const id = queue[index];
      if (!id || seen.has(id) || hidden.has(id)) continue;
      seen.add(id);
      hidden.add(id);
      const child = byId.get(id);
      if (child) queue.push(...child.children);
    }
  }
  return hidden;
}

function breadcrumbsFor(node: GraphNode, byId: Map<string, GraphNode>): TraceCrumb[] {
  const crumbs: TraceCrumb[] = [];
  const seen = new Set<string>([node.id]);
  let cursor = node.parentId ? byId.get(node.parentId) : undefined;
  while (cursor && !seen.has(cursor.id) && crumbs.length < 8) {
    seen.add(cursor.id);
    crumbs.unshift({ id: cursor.id, label: cursor.label });
    cursor = cursor.parentId ? byId.get(cursor.parentId) : undefined;
  }
  return crumbs;
}

export function toFlowGraph(graph: SessionGraph): {
  nodes: TraceFlowNode[];
  edges: TraceFlowEdge[];
} {
  const byId = new Map(graph.nodes.map((node) => [node.id, node]));
  const hidden = hiddenNodeIds(graph.nodes);
  const visible = graph.nodes.filter((node) => !hidden.has(node.id));
  const groups = new Set(visible.filter((node) => node.kind === 'subagent').map((node) => node.id));

  const nodes: TraceFlowNode[] = visible.map((node) => {
    const parent = node.parentId && groups.has(node.parentId) ? byId.get(node.parentId) : undefined;
    return {
      id: node.id,
      type: node.kind === 'subagent' ? 'subagent' : 'trace',
      position: { x: node.x - (parent?.x ?? 0), y: node.y - (parent?.y ?? 0) },
      style: { width: node.width, height: node.height },
      ...(parent ? { parentId: parent.id } : {}),
      data: {
        kind: node.kind as TraceKind,
        label: node.label,
        sessionId: node.sessionId,
        spanId: node.spanId ?? null,
        parentId: node.parentId ?? null,
        depth: node.depth,
        durationMs: node.durationMs,
        tokens: node.tokens ?? null,
        expandable: node.expandable,
        expanded: node.expanded,
        childCount: node.children.length,
        contentRef: node.contentRef ?? null,
        errorType: node.errorType ?? null,
        excerpt: clipExcerpt(node.label),
        breadcrumb: breadcrumbsFor(node, byId),
      },
    };
  });

  const visibleIds = new Set(visible.map((node) => node.id));
  const edges: TraceFlowEdge[] = [];
  for (const edge of graph.edges) {
    if (!visibleIds.has(edge.source) || !visibleIds.has(edge.target)) continue;
    const isBatch = byId.get(edge.source)?.kind === 'toolBatch' || edge.callCount > 1;
    const data: TraceEdgeData = {
      callCount: edge.callCount,
      totalDurationMs: edge.totalDurationMs,
      avgDurationMs: edge.avgDurationMs,
      errorCount: edge.errorCount,
      intensity: edge.intensity,
      label: edge.label,
      toolNames: [...edge.toolNames],
      expandSpanId: byId.get(edge.source)?.spanId ?? null,
    };
    edges.push({
      id: edge.id,
      source: edge.source,
      target: edge.target,
      type: isBatch ? 'toolBatch' : 'smoothstep',
      data,
      label: isBatch ? `${edge.callCount} × · ${formatDuration(edge.avgDurationMs)}` : edge.label,
    });
  }
  return { nodes, edges };
}
