import type cytoscape from 'cytoscape';
import { boxSize, layoutMap, type Point } from './layout';
import { edgeWidth, nodeLabel, stateOf, tagColor, type MapData } from './model';

export interface Drawing {
  elements: cytoscape.ElementDefinition[];
  /** Centres of the boxes that hold no other box, for the preset layout. */
  positions: Map<string, Point>;
}

/** What Cytoscape is given for one answer: the boxes (nested through `parent`), the edges and where the leaves go. */
export function drawMap(map: MapData, showChanges: boolean, scheme: 'light' | 'dark'): Drawing {
  const tagMode = map.mode === 'tag';
  const sizes = new Map(map.nodes.map((node) => [node.key, boxSize(node, tagMode, showChanges)]));
  const positions = layoutMap(map, (node) => sizes.get(node.key) ?? { w: 0, h: 0 });
  const elements: cytoscape.ElementDefinition[] = map.nodes.map((node) => {
    const state = stateOf(node, tagMode);
    const classes = [
      state === 'collapsed' && 'exp',
      state === 'open' && 'cmp',
      state === 'leaf' && 'leaf',
      tagMode && 'tagn',
      showChanges && node.changed && 'chg',
    ].filter(Boolean);
    const start = positions.get(node.key);
    return {
      group: 'nodes',
      data: {
        id: node.key,
        label: nodeLabel(node, tagMode, showChanges),
        parent: node.parent,
        w: sizes.get(node.key)?.w,
        h: sizes.get(node.key)?.h,
        color: tagMode ? tagColor(node.name, scheme) : undefined,
      },
      classes: classes.join(' '),
      position: start ? { ...start } : undefined,
    };
  });
  for (const edge of map.edges) {
    elements.push({
      group: 'edges',
      data: {
        id: `${edge.from}>${edge.to}`,
        source: edge.from,
        target: edge.to,
        weight: edge.weight,
        lw: edgeWidth(edge.weight),
      },
    });
  }
  return { elements, positions };
}
