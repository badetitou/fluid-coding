import type { SessionGraph } from '@fluid-coding/contracts';
import type { TraceFlowNode } from './flowTypes';

/** Pure helpers for the live analysis view: diff, position-preserving merge, polling policy. */

const POLL_INTERVAL_MS = 1000;
/** The graph carries no "running" signal, so polling slows down after this many unchanged polls. */
export const MAX_IDLE_POLLS = 10;
const IDLE_POLL_INTERVAL_MS = 3000;
export const ERROR_RETRY_MS = 3000;
/** An unknown selection (404) will not appear by retrying: show the error once and stop polling. */
export function shouldRetryAfterError(status: number | null): boolean {
  return status !== 404;
}

/** At most this many nodes carry a CSS animation at once. */
export const MAX_ANIMATED = 30;
export const FOLLOW_DURATION_MS = 400;

interface GraphDiff {
  added: string[];
  removed: string[];
  newest: string | null;
}

/** `visible` limits `added` (and so `newest`) to nodes actually on screen. */
export function diffGraph(
  prevNodeIds: ReadonlySet<string>,
  next: SessionGraph,
  visible?: ReadonlySet<string>,
): GraphDiff {
  const nextIds = new Set(next.nodes.map((node) => node.id));
  const added = next.nodes
    .map((node) => node.id)
    .filter((id) => !prevNodeIds.has(id) && (!visible || visible.has(id)));
  const removed = [...prevNodeIds].filter((id) => !nextIds.has(id));
  return { added, removed, newest: added.length ? (added[added.length - 1] ?? null) : null };
}

/** Change fingerprint: stats plus every node's identity, label, error, placement and state. */
export function graphSignature(graph: SessionGraph): string {
  const { nodeCount, edgeCount, toolCallCount, totalDurationMs } = graph.stats;
  const nodes = graph.nodes
    .map((n) =>
      [n.id, n.label, n.errorType ?? '', n.parentId ?? '', n.x, n.y, n.durationMs, n.expanded ? 1 : 0].join('~'),
    )
    .join('|');
  return `${nodeCount}:${edgeCount}:${toolCallCount}:${totalDurationMs}:${nodes}`;
}

export function nextIdleCount(idle: number, prev: SessionGraph | null, next: SessionGraph): number {
  return prev && graphSignature(prev) === graphSignature(next) ? idle + 1 : 0;
}

/** 1 s while the graph changes, 3 s once it has been unchanged for MAX_IDLE_POLLS polls. */
export function pollDelay(idle: number): number {
  return idle >= MAX_IDLE_POLLS ? IDLE_POLL_INTERVAL_MS : POLL_INTERVAL_MS;
}

/**
 * Keeps the measured size and selection of nodes already on screen. Their position and parent
 * follow the new layout, except for nodes the user dragged, which keep their position.
 * New nodes take their laid-out position. Removed nodes disappear.
 */
export function mergeNodes(
  current: readonly TraceFlowNode[],
  incoming: readonly TraceFlowNode[],
  dragged: ReadonlySet<string> = new Set(),
): TraceFlowNode[] {
  const byId = new Map(current.map((node) => [node.id, node]));
  return incoming.map((node) => {
    const old = byId.get(node.id);
    if (!old) return node;
    const { parentId: _drop, ...rest } = old;
    return {
      ...rest,
      type: node.type,
      data: node.data,
      style: node.style,
      position: dragged.has(node.id) ? old.position : node.position,
      ...(node.parentId ? { parentId: node.parentId } : {}),
    };
  });
}

/** Marks up to `budget` of the added ids as animated: the newest gets the ring, the rest pop. */
export function animationPlan(
  added: readonly string[],
  newest: string | null,
  budget: number,
): Map<string, 'pop' | 'ring'> {
  const plan = new Map<string, 'pop' | 'ring'>();
  const room = Math.max(0, Math.min(budget, MAX_ANIMATED));
  const picked = added.slice(Math.max(0, added.length - room));
  for (const id of picked) plan.set(id, id === newest ? 'ring' : 'pop');
  return plan;
}

export function summarizeAdded(count: number): string {
  if (count <= 0) return '';
  return `${count} new node${count === 1 ? '' : 's'}`;
}
