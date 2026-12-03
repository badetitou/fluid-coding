import { useState } from 'react';
import type { CodeGraphNode } from '@fluid-coding/contracts';
import { ROW_HEIGHT, VIEWPORT_HEIGHT, locationOf, overlayLabel, visibleRows, type OverlayOf } from './model';

interface GraphNodeListProps {
  nodes: CodeGraphNode[];
  /** Node indices in display order; only the visible slice is rendered. */
  order: number[];
  overlayOf: OverlayOf;
  activeIndex: number | null;
  onActivate: (index: number) => void;
}

/** A virtualized list of graph nodes: a fixed-height window over the ordered rows (docs/quality/performance.md). */
export function GraphNodeList({ nodes, order, overlayOf, activeIndex, onActivate }: GraphNodeListProps) {
  const [scrollTop, setScrollTop] = useState(0);
  const { start, end } = visibleRows(scrollTop, order.length);
  const rows = order.slice(start, end);

  return (
    <div
      className="graph-viewport"
      role="region"
      aria-label="Graph nodes"
      tabIndex={0}
      style={{ height: VIEWPORT_HEIGHT }}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
    >
      <ul className="graph-spacer" style={{ height: order.length * ROW_HEIGHT }}>
        {rows.map((index, offset) => {
          const node = nodes[index];
          if (!node) return null;
          const overlay = overlayOf(node.cell);
          const location = locationOf(node);
          return (
            <li
              key={node.key}
              className="graph-row"
              data-overlay={overlay.changed ? 'changed' : overlay.distance !== null ? 'impacted' : 'none'}
              style={{ top: (start + offset) * ROW_HEIGHT, height: ROW_HEIGHT }}
            >
              <button
                type="button"
                className="graph-row-button"
                aria-current={activeIndex === index ? 'true' : undefined}
                onClick={() => onActivate(index)}
              >
                <code>{node.name}</code>
                <span className="graph-row-kind">{node.kind}</span>
                <span className="graph-row-cell">{node.cell ?? 'unassigned'}</span>
                <span className="graph-row-overlay">{overlayLabel(overlay)}</span>
                {location ? <span className="graph-row-location">{location}</span> : null}
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
