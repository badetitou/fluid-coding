import type cytoscape from 'cytoscape';
import { passesBehind, type Rect } from './layout';

// Imperative helpers on a live Cytoscape instance: view fitting, edge softening and overlay placement.
// They only read geometry Cytoscape already computed; nothing here decides what the map contains.

const READABLE_ZOOM = 0.6;
const BOX = { includeLabels: false, includeEdges: false, includeOverlays: false } as const;

/** Fits everything, but never below a readable zoom: past that it pans to the top-left instead. */
export function fitView(cy: cytoscape.Core): boolean {
  cy.fit(undefined, 36);
  if (cy.zoom() >= READABLE_ZOOM) return false;
  const box = cy.elements().boundingBox();
  cy.zoom(READABLE_ZOOM);
  cy.pan({
    x: cy.width() / 2 - (READABLE_ZOOM * (box.x1 + box.x2)) / 2,
    y: 30 - READABLE_ZOOM * box.y1,
  });
  return true;
}

/** Fades the edges that run behind a box that is neither of their ends nor holds one. */
export function softenEdges(cy: cytoscape.Core): void {
  const boxes: Rect[] = cy.nodes(':parent').map((node) => ({ key: node.id(), ...node.boundingBox(BOX) }));
  cy.batch(() => {
    cy.edges().forEach((edge) => {
      const ends = new Set<string>();
      for (const end of [edge.source(), edge.target()]) {
        ends.add(end.id());
        end.ancestors().forEach((ancestor) => {
          ends.add(ancestor.id());
        });
      }
      edge.toggleClass('behind', passesBehind(edge.source().position(), edge.target().position(), boxes, ends));
    });
  });
}

/** Moves the badge and chip elements of the overlay onto their boxes, at the current pan and zoom. */
export function placeOverlay(cy: cytoscape.Core, overlay: HTMLElement): void {
  const zoom = cy.zoom();
  const scale = Math.min(1, Math.max(READABLE_ZOOM, zoom));
  for (const child of Array.from(overlay.children)) {
    if (!(child instanceof HTMLElement)) continue;
    const node = cy.getElementById(child.dataset.key ?? '');
    const kind = child.dataset.kind;
    child.hidden = node.empty();
    if (node.empty()) continue;
    const box = node.renderedBoundingBox(BOX);
    const style = child.style;
    if (kind === 'badge') {
      style.left = `${box.x2}px`;
      style.top = `${box.y1}px`;
      style.transform = `translate(-50%,-50%) scale(${scale})`;
    } else if (kind === 'chip-open') {
      style.left = `${box.x2 - 22 * zoom}px`;
      style.top = `${box.y1 + 18 * zoom}px`;
      style.transform = `translate(-100%,-50%) scale(${scale})`;
      style.transformOrigin = 'right center';
    } else {
      style.left = `${box.x1 - 2}px`;
      style.top = `${box.y1}px`;
      style.transform = `translate(0,-50%) scale(${scale})`;
      style.transformOrigin = 'left center';
    }
  }
}
