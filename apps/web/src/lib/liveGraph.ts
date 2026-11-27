import type { SessionGraph } from '@fluid-coding/contracts';
import type { TraceFlowNode } from './flowTypes';

/** Pure helpers for the live analysis view: diff, position-preserving merge, polling policy. */

export const POLL_INTERVAL_MS = 1000;
/** The graph carries no "running" signal, so polling stops after this many unchanged polls. */
export const MAX_IDLE_POLLS = 10;
/** At most this many nodes carry a CSS animation at once. */
export const MAX_ANIMATED = 30;
export const FOLLOW_DURATION_MS = 400;

export interface GraphDiff {
  added: string[];
  removed: string[];
  newest: string | null;
}

export function diffGraph(prevNodeIds: ReadonlySet<string>, next: SessionGraph): GraphDiff {
  const nextIds = new Set(next.nodes.map((node) => node.id));
  const added = next.nodes.map((node) => node.id).filter((id) => !prevNodeIds.has(id));
  const removed = [...prevNodeIds].filter((id) => !nextIds.has(id));
  return { added, removed, newest: added.length ? (added[added.length - 1] ?? null) : null };
}

/** Cheap change fingerprint: a growing run changes at least one of these. */
export function graphSignature(graph: SessionGraph): string {
  const { nodeCount, edgeCount, toolCallCount, totalDurationMs } = graph.stats;
  return `${nodeCount}:${edgeCount}:${toolCallCount}:${totalDurationMs}`;
}

export function nextIdleCount(idle: number, prev: SessionGraph | null, next: SessionGraph): number {
  return prev && graphSignature(prev) === graphSignature(next) ? idle + 1 : 0;
}

export function shouldPoll(idle: number): boolean {
  return idle < MAX_IDLE_POLLS;
}

/**
 * Keeps the position (and measured size) of nodes already on screen, including user drags;
 * new nodes take their laid-out position. Removed nodes disappear.
 */
export function mergeNodes(
  current: readonly TraceFlowNode[],
  incoming: readonly TraceFlowNode[],
): TraceFlowNode[] {
  const byId = new Map(current.map((node) => [node.id, node]));
  return incoming.map((node) => {
    const old = byId.get(node.id);
    return old ? { ...old, type: node.type, data: node.data, style: node.style } : node;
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
