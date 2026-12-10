import '../../styles/map.css';
import { ViewShell } from '../../components/view/ViewShell';
import { EntityList } from './EntityList';
import { MapCanvas } from './MapCanvas';
import { MapNotice } from './MapNotice';
import { MapPanel } from './MapPanel';
import { MapToolbar } from './MapToolbar';
import { MapKeys, TagLegend } from './TagLegend';
import { TagPatterns } from './TagBadge';
import { legendOf, mapSummary } from './model';
import { useMapView } from './useMapView';
import { useReducedMotion } from './useReducedMotion';

/**
 * The `architectural-map` review tab (ADR-0081): entities as nested boxes, relations lifted by the server to
 * what is drawn, tags as badges and the current diff on top. Drawn in the review shell; lazy, and Cytoscape
 * loads in its own chunk.
 */
function MapTab() {
  const view = useMapView();
  const reducedMotion = useReducedMotion();
  const { map, resource } = view;
  const legend = map ? legendOf(map.nodes) : [];
  const waiting = map === null && (resource.phase === 'loading' || resource.phase === 'indexing');
  const failedOver = map && (resource.phase === 'failed' || resource.phase === 'error');
  return (
    <ViewShell
      className="map-page"
      busy={resource.phase === 'loading'}
      summary={
        <span role="status">
          {map ? mapSummary(map) : 'Entities as nested boxes, tags as badges, relations lifted to the visible level.'}
        </span>
      }
      toolbar={
        <>
          <MapToolbar
            seed={view.seed}
            mode={view.mode}
            showChanges={view.showChanges}
            disabled={waiting}
            onSeed={view.setSeed}
            onMode={view.setMode}
            onChanges={view.setShowChanges}
          />
          <TagLegend entries={legend} />
        </>
      }
    >
      {failedOver ? (
        <p className="map-alert" role="alert">
          {resource.phase === 'failed' ? `${resource.code}: ${resource.message}` : resource.message}{' '}
          <button type="button" className="btn btn-small" onClick={view.reload}>
            Retry
          </button>
        </p>
      ) : null}
      <div className="map-main">
        <div className="map-stage">
          {map ? (
            <MapCanvas
              map={map}
              showChanges={view.showChanges}
              selected={view.selected}
              reducedMotion={reducedMotion}
              onSelect={view.setSelected}
              onToggle={view.toggle}
            />
          ) : (
            <div className="map-canvas map-canvas-empty">
              <MapNotice resource={resource} seed={view.seed} onRetry={view.reload} onSeedAll={() => view.setSeed('all')} />
            </div>
          )}
          <MapKeys />
        </div>
        <MapPanel node={view.selectedNode} />
      </div>
      <details className="map-list">
        <summary>Entity list (keyboard and screen reader alternative to the graph)</summary>
        {map ? (
          <EntityList map={map} showChanges={view.showChanges} selected={view.selected} onSelect={view.setSelected} onToggle={view.toggle} />
        ) : (
          <p className="map-fine">{resource.phase === 'loading' ? 'Loading entities...' : 'No entities. Choose a seed.'}</p>
        )}
      </details>
      <TagPatterns tagIds={legend.map((entry) => entry.tagId)} />
    </ViewShell>
  );
}

export default MapTab;
