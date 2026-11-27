import { useCallback, useEffect, useRef, useState } from 'react';
import { useReactFlow, type NodeChangeset } from '@xyflow/react';
import type { SessionGraph } from '@fluid-coding/contracts';
import type { TraceFlowNode } from '../../lib/sessionAnalysis';
import {
  animationPlan,
  diffGraph,
  FOLLOW_DURATION_MS,
  MAX_ANIMATED,
  mergeNodes,
  summarizeAdded,
} from '../../lib/liveGraph';

const RING_MS = 700;
const ANNOUNCE_MS = 2000;

function reducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Merges graph updates into canvas state without refit, animates arrivals, follows the newest. */
export function useLiveCanvas(graph: SessionGraph, mapped: TraceFlowNode[], live: boolean) {
  const { setCenter, getZoom } = useReactFlow();
  const [nodes, setNodes] = useState<TraceFlowNode[]>(mapped);
  const [follow, setFollow] = useState(true);
  const [announcement, setAnnouncement] = useState('');
  const knownIds = useRef(new Set(graph.nodes.map((node) => node.id)));
  const animating = useRef(new Set<string>());
  const pending = useRef(0);
  const announceTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const resetTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const dragged = useRef(new Set<string>());
  const followRef = useRef(follow);
  followRef.current = follow;

  useEffect(() => {
    const diff = diffGraph(knownIds.current, graph, new Set(mapped.map((node) => node.id)));
    knownIds.current = new Set(graph.nodes.map((node) => node.id));
    const reduce = reducedMotion();
    const plan =
      live && !reduce
        ? animationPlan(diff.added, diff.newest, MAX_ANIMATED - animating.current.size)
        : new Map<string, 'pop' | 'ring'>();
    setNodes((current) =>
      mergeNodes(current, mapped, dragged.current).map((node) => {
        const fresh = plan.get(node.id);
        return fresh ? { ...node, data: { ...node.data, fresh } } : node;
      }),
    );
    const ids = [...plan.keys()];
    ids.forEach((id) => animating.current.add(id));
    if (ids.length) {
      setTimeout(() => {
        ids.forEach((id) => animating.current.delete(id));
        const done = new Set(ids);
        setNodes((current) =>
          current.map((node) =>
            done.has(node.id) && node.data.fresh ? { ...node, data: { ...node.data, fresh: null } } : node,
          ),
        );
      }, RING_MS);
    }

    if (live && diff.added.length) {
      pending.current += diff.added.length;
      announceTimer.current ??= setTimeout(() => {
        const text = summarizeAdded(pending.current);
        pending.current = 0;
        // Clear first so an identical message is announced again.
        setAnnouncement('');
        clearTimeout(resetTimer.current);
        resetTimer.current = setTimeout(() => setAnnouncement(text), 50);
        announceTimer.current = undefined;
      }, ANNOUNCE_MS);
    }
    const target = diff.newest ? graph.nodes.find((node) => node.id === diff.newest) : undefined;
    if (live && followRef.current && target) {
      void setCenter(target.x + target.width / 2, target.y + target.height / 2, {
        zoom: getZoom(),
        duration: reduce ? 0 : FOLLOW_DURATION_MS,
      });
    }
  }, [graph, mapped, live, setCenter, getZoom]);

  useEffect(
    () => () => {
      clearTimeout(announceTimer.current);
      clearTimeout(resetTimer.current);
    },
    [],
  );

  const onNodesChange = useCallback((changes: NodeChangeset<TraceFlowNode>) => {
    setNodes((current) => changes.applyTo(current));
  }, []);
  const onNodeDragStop = useCallback((_event: unknown, node: { id: string }) => {
    dragged.current.add(node.id);
  }, []);
  const stopFollow = useCallback(() => setFollow(false), []);
  /** A user-initiated move carries a DOM event; programmatic setCenter passes null. */
  const onMoveStart = useCallback((event: MouseEvent | TouchEvent | null) => {
    if (event) setFollow(false);
  }, []);

  return { nodes, onNodesChange, onNodeDragStop, follow, setFollow, stopFollow, onMoveStart, announcement };
}
