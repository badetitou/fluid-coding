import { useEffect, useMemo, useRef, useState } from 'react';
import type { TagsMapMode } from '@fluid-coding/contracts';
import { buildRequest, reconcileSelection, toggled, type MapData, type MapNode, type Seed } from './model';
import { useMapResource } from './useMapResource';

/**
 * The page's state: what the reader chose (seed, grouping, changes, expanded boxes, selection) and the
 * server's answer to it. The choices are the only inputs of the question; nothing is derived from the
 * graph here beyond keeping the selection on a box that is still drawn.
 */
export function useMapView() {
  const [seed, setSeed] = useState<Seed>('all');
  const [mode, setMode] = useState<TagsMapMode>('containment');
  const [showChanges, setShowChanges] = useState(false);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [selected, setSelected] = useState<string | null>(null);
  const [changedRoots, setChangedRoots] = useState<readonly string[]>([]);
  const request = buildRequest(seed, mode, expanded, changedRoots);
  const { resource, map, reload } = useMapResource(request);

  const drawn = useRef<readonly MapNode[]>([]);
  useEffect(() => {
    const nodes = map?.nodes ?? [];
    setSelected((current) => reconcileSelection(current, drawn.current, nodes));
    drawn.current = nodes;
    setChangedRoots((current) => {
      const next = map?.changedRoots ?? current;
      return next.join('\n') === current.join('\n') ? current : next;
    });
  }, [map]);

  const nodes = useMemo(() => new Map((map?.nodes ?? []).map((node) => [node.key, node])), [map]);
  /** Expand a collapsed box, collapse an open one. */
  const toggle = (key: string) => {
    const node = nodes.get(key);
    if (node && (node.expandable || expanded.has(key))) setExpanded((set) => toggled(set, key, node.expandable));
  };
  return {
    seed,
    mode,
    showChanges,
    selected,
    selectedNode: selected ? (nodes.get(selected) ?? null) : null,
    resource,
    map: map as MapData | null,
    reload,
    setSeed,
    setMode,
    setShowChanges,
    setSelected,
    toggle,
  };
}
