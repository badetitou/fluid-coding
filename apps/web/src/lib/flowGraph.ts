import { Position } from '@xyflow/react';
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
  // Containers draw their children inside their box: a subagent group and an open tool batch. Their
  // children are React Flow children, so they move with the box and cannot be dragged out of it.
  const containers = new Set(
    visible
      .filter((node) => node.kind === 'subagent' || (node.kind === 'toolBatch' && node.expanded))
      .map((node) => node.id),
  );

  // The nearest container above a node holds it, even through a turn in between: the server lays a
  // sub-agent's whole subtree out inside its box.
  const containerOf = (node: GraphNode): GraphNode | undefined => {
    const seen = new Set<string>();
    let cursor = node.parentId ? byId.get(node.parentId) : undefined;
    while (cursor && !seen.has(cursor.id)) {
      if (containers.has(cursor.id)) return cursor;
      seen.add(cursor.id);
      cursor = cursor.parentId ? byId.get(cursor.parentId) : undefined;
    }
    return undefined;
  };

  // Edges leave a node on the side the tree grows towards and enter the next one opposite.
  const right = graph.direction === 'right';
  const sourcePosition = right ? Position.Right : Position.Bottom;
  const targetPosition = right ? Position.Left : Position.Top;

  const nodes: TraceFlowNode[] = visible.map((node) => {
    const parent = containerOf(node);
    return {
      id: node.id,
      sourcePosition,
      targetPosition,
      type: node.kind === 'subagent' ? 'subagent' : 'trace',
      position: { x: node.x - (parent?.x ?? 0), y: node.y - (parent?.y ?? 0) },
      style: { width: node.width, height: node.height },
      ...(parent ? { parentId: parent.id, extent: 'parent' as const } : {}),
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
    // Edges with calls carry them into a tool batch or an MCP server; the rest link a node to its
    // parent and carry no label.
    const isBatch = edge.callCount > 0;
    const target = byId.get(edge.target);
    const data: TraceEdgeData = {
      callCount: edge.callCount,
      totalDurationMs: edge.totalDurationMs,
      avgDurationMs: edge.avgDurationMs,
      errorCount: edge.errorCount,
      intensity: edge.intensity,
      label: edge.label,
      toolNames: [...edge.toolNames],
      expandSpanId: target?.kind === 'toolBatch' ? (target.spanId ?? null) : null,
    };
    edges.push({
      id: edge.id,
      source: edge.source,
      target: edge.target,
      type: isBatch ? 'toolBatch' : 'smoothstep',
      data,
      ...(isBatch ? { label: `${edge.callCount} × · ${formatDuration(edge.avgDurationMs)}` } : {}),
    });
  }
  return { nodes, edges };
}
