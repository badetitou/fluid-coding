import type { GraphNode, SessionGraph } from '@fluid-coding/contracts';
import { clipExcerpt, formatDuration } from './flowFormat';
import type {
  TraceCrumb,
  TraceEdgeData,
  TraceFlowEdge,
  TraceFlowNode,
  TraceKind,
} from './flowTypes';

/** Maps the server-built graph to React Flow nodes/edges without recomputing semantics. */
export * from './flowFormat';
export * from './flowTypes';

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

/** Above any group-nested batch, which React Flow lifts by its nesting depth. */
export const TOOL_Z_INDEX = 10;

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
      // A batch inside a subagent is lifted with its group; its tool rows must stay above it.
      ...(node.kind === 'tool' ? { zIndex: TOOL_Z_INDEX } : {}),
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
