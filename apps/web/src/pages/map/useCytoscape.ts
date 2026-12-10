import { useCallback, useEffect, useRef, useState, type RefObject } from 'react';
import type cytoscape from 'cytoscape';
import { mapStylesheet, readTokens } from './cyStyle';
import { fitView, placeOverlay, softenEdges } from './cyView';
import { drawMap } from './elements';
import type { MapData } from './model';
import { useTagLooks } from './TagLooksContext';

export interface CyScene {
  map: MapData;
  showChanges: boolean;
  selected: string | null;
  reducedMotion: boolean;
}

export interface CyHandlers {
  onSelect: (key: string | null) => void;
  /** Expand a collapsed box, or collapse an open one; the page knows which. */
  onToggle: (key: string) => void;
}

const HEADER_PX = 30;

/**
 * Cytoscape, loaded on demand, drawing the answer the server gave. It lays boxes out from the pure
 * `layoutMap`, forwards taps to the page and keeps the overlay (badges, change chips) on its boxes.
 * `failed` is true when the library could not be loaded; the entity list still works then.
 */
export function useCytoscape(
  host: RefObject<HTMLDivElement | null>,
  overlay: RefObject<HTMLDivElement | null>,
  scene: CyScene,
  handlers: CyHandlers,
): { failed: boolean; fit: () => void } {
  const cyRef = useRef<cytoscape.Core | null>(null);
  const [version, setVersion] = useState(0);
  const [failed, setFailed] = useState(false);
  const looks = useTagLooks();
  const latest = useRef({ handlers, scene });
  latest.current = { handlers, scene };

  useEffect(() => {
    let dead = false;
    let frame = 0;
    const place = () => {
      frame = 0;
      if (cyRef.current && overlay.current) placeOverlay(cyRef.current, overlay.current);
    };
    import('cytoscape')
      .then(({ default: cytoscape }) => {
        if (dead || !host.current) return;
        const cy = cytoscape({
          container: host.current,
          elements: [],
          style: mapStylesheet(readTokens()),
          minZoom: 0.25,
          maxZoom: 2.5,
          wheelSensitivity: 0.25,
          boxSelectionEnabled: false,
        });
        cy.on('render', () => {
          if (!frame) frame = requestAnimationFrame(place);
        });
        cy.on('tap', 'node', (event) => {
          const node = event.target as cytoscape.NodeSingular;
          const key = node.id();
          const header = node.hasClass('cmp') && event.renderedPosition.y - node.renderedBoundingBox().y1 < HEADER_PX * cy.zoom() + 8;
          if (node.hasClass('exp') || header) latest.current.handlers.onToggle(key);
          latest.current.handlers.onSelect(key);
        });
        cy.on('tap', (event) => {
          if (event.target === cy) latest.current.handlers.onSelect(null);
        });
        cyRef.current = cy;
        setVersion((value) => value + 1);
      })
      .catch(() => setFailed(true));
    const watch = new MutationObserver(() => setVersion((value) => value + 1));
    watch.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme', 'class'],
    });
    const resize = () => cyRef.current?.resize();
    window.addEventListener('resize', resize);
    return () => {
      dead = true;
      if (frame) cancelAnimationFrame(frame);
      watch.disconnect();
      window.removeEventListener('resize', resize);
      cyRef.current?.destroy();
      cyRef.current = null;
    };
  }, [host, overlay]);

  const { map, showChanges, reducedMotion } = scene;
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    const tokens = readTokens();
    const { elements, positions } = drawMap(map, showChanges, tokens.scheme === 'light' ? 'light' : 'dark', looks);
    const before = new Map(cy.nodes().map((node) => [node.id(), { ...node.position() }]));
    for (const element of elements) {
      const start = before.get(String(element.data.id)) ?? before.get(String(element.data.parent));
      if (element.group === 'nodes' && start) element.position = { ...start };
    }
    cy.style(mapStylesheet(tokens));
    cy.batch(() => {
      cy.elements().remove();
      cy.add(elements);
    });
    const layout = cy.layout({
      name: 'preset',
      positions: Object.fromEntries(positions),
      animate: before.size > 0 && !reducedMotion,
      animationDuration: 380,
      fit: false,
    });
    layout.one('layoutstop', () => {
      fitView(cy);
      softenEdges(cy);
      applySelection(cy, latest.current.scene.selected);
      if (overlay.current) placeOverlay(cy, overlay.current);
    });
    layout.run();
  }, [version, map, showChanges, reducedMotion, overlay, looks]);

  useEffect(() => {
    if (cyRef.current) applySelection(cyRef.current, scene.selected);
  }, [scene.selected, version, map]);

  const fit = useCallback(() => {
    cyRef.current?.animate(
      { fit: { eles: cyRef.current.elements(), padding: 36 } },
      { duration: latest.current.scene.reducedMotion ? 0 : 250 },
    );
  }, []);
  return { failed, fit };
}

function applySelection(cy: cytoscape.Core, selected: string | null): void {
  cy.elements().unselect();
  cy.edges().removeClass('hl');
  const node = selected ? cy.getElementById(selected) : null;
  if (node && node.nonempty()) {
    node.select();
    node.connectedEdges().addClass('hl');
  }
}
