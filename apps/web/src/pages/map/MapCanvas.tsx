import { useRef, type KeyboardEvent } from 'react';
import { BadgeOverlay } from './BadgeOverlay';
import { stepKey, type MapData } from './model';
import { useCytoscape } from './useCytoscape';

interface CanvasProps {
  map: MapData;
  showChanges: boolean;
  selected: string | null;
  reducedMotion: boolean;
  onSelect: (key: string | null) => void;
  onToggle: (key: string) => void;
}

/**
 * The Cytoscape canvas. Focused, the arrows step through the boxes in the server's order, Enter or Space
 * expands or collapses the selected one and Escape clears the selection; the entity list is the full
 * keyboard alternative.
 */
export function MapCanvas({ map, showChanges, selected, reducedMotion, onSelect, onToggle }: CanvasProps) {
  const host = useRef<HTMLDivElement>(null);
  const overlay = useRef<HTMLDivElement>(null);
  const { failed, fit } = useCytoscape(host, overlay, { map, showChanges, selected, reducedMotion }, { onSelect, onToggle });
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const keys = map.nodes.map((node) => node.key);
    if (event.key === 'Escape') onSelect(null);
    else if ((event.key === 'Enter' || event.key === ' ') && selected) onToggle(selected);
    else if (event.key.startsWith('Arrow')) onSelect(stepKey(keys, selected, /Right|Down/.test(event.key) ? 1 : -1));
    else return;
    event.preventDefault();
  };
  const tagMode = map.mode === 'tag';
  return (
    <div className="map-canvas">
      <div
        ref={host}
        className="map-cy"
        tabIndex={0}
        role="application"
        aria-label="Architectural map graph. Arrows move between boxes, Enter expands or collapses, Escape clears. The entity list below does the same without the graph."
        onKeyDown={onKeyDown}
      />
      <BadgeOverlay nodes={map.nodes} tagMode={tagMode} showChanges={showChanges} innerRef={overlay} />
      <div className="map-tools">
        <button type="button" className="btn btn-small" onClick={fit}>
          Zoom fit
        </button>
      </div>
      <p className="map-hint">
        {failed
          ? 'The graph library could not be loaded. The entity list below still works.'
          : tagMode
            ? 'Each tag is a node. Edges add up the relations between their members.'
            : 'Click a dashed box to expand it, the header of an open box to collapse it. Scroll to zoom, drag to pan.'}
      </p>
    </div>
  );
}
