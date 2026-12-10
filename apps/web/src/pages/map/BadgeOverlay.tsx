import type { RefObject } from 'react';
import { TagBadge } from './TagBadge';
import { changeChip, stateOf, type MapNode } from './model';

interface OverlayProps {
  nodes: readonly MapNode[];
  tagMode: boolean;
  showChanges: boolean;
  /** The element the canvas hook positions: badges and chips follow their boxes through pan and zoom. */
  innerRef: RefObject<HTMLDivElement | null>;
}

/**
 * Tag badges and change chips drawn over the canvas. Each carries its box key and kind as data; the
 * canvas hook moves them, so panning never re-renders React. They are decoration for sighted users: the
 * same facts are in the entity list and the side panel as text.
 */
export function BadgeOverlay({ nodes, tagMode, showChanges, innerRef }: OverlayProps) {
  return (
    <div className="map-overlay" ref={innerRef} aria-hidden="true">
      {nodes.flatMap((node) => {
        const chip = changeChip(node, tagMode, showChanges);
        const items = [];
        if (node.tags.length > 0) {
          items.push(
            <div key={`b:${node.key}`} className="map-bdg" data-key={node.key} data-kind="badge">
              <TagBadge tags={node.tags} />
            </div>,
          );
        }
        if (chip) {
          const open = stateOf(node, tagMode) === 'open';
          items.push(
            <div key={`c:${node.key}`} className="map-chip" data-key={node.key} data-kind={open ? 'chip-open' : 'chip'}>
              {chip}
            </div>,
          );
        }
        return items;
      })}
    </div>
  );
}
