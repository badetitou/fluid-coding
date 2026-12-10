import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import '../../styles/map.css';
import { PageHeader } from '../../components/PageHeader';
import { EntityList } from './EntityList';
import { MapCanvas } from './MapCanvas';
import { MapNotice } from './MapNotice';
import { MapPanel } from './MapPanel';
import { MapToolbar } from './MapToolbar';
import { MapKeys, TagLegend } from './TagLegend';
import { TagPatterns } from './TagBadge';
import { TagLooksContext } from './TagLooksContext';
import { legendOf, mapSummary, withLabels } from './model';
import { useTagDefinitions } from './useTagLooks';
import { useMapView } from './useMapView';
import { useReducedMotion } from './useReducedMotion';

/**
 * The architectural map (ADR-0081): entities as nested boxes, relations lifted by the server to what is
 * drawn, tags as badges and the current diff on top. Lazy route; Cytoscape loads in its own chunk.
 */
function MapPage() {
  const view = useMapView();
  const reducedMotion = useReducedMotion();
  const looks = useTagDefinitions();
  const { resource } = view;
  const map = useMemo(() => (view.map ? withLabels(view.map, looks) : null), [view.map, looks]);
  const selectedNode = map?.nodes.find((node) => node.key === view.selected) ?? null;
  const legend = map ? legendOf(map.nodes, looks) : [];
  const waiting = map === null && (resource.phase === 'loading' || resource.phase === 'indexing');
  const failedOver = map && (resource.phase === 'failed' || resource.phase === 'error');
  return (
    <TagLooksContext.Provider value={looks}>
      <div className="page map-page">
        <PageHeader
          title="Architectural map"
          actions={
            <Link className="btn btn-small" to="/tags">
              Manage tags
            </Link>
          }
        />
        <p className="map-summary" role="status">
          {map ? mapSummary(map) : 'Entities as nested boxes, tags as badges, relations lifted to the visible level.'}
        </p>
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
        {failedOver ? (
          <p className="map-alert" role="alert">
            {resource.phase === 'failed' ? `${resource.code}: ${resource.message}` : resource.message}{' '}
            <button type="button" className="btn btn-small" onClick={view.reload}>
              Retry
            </button>
          </p>
        ) : null}
        <div className="map-main" aria-busy={resource.phase === 'loading' || undefined}>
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
          <MapPanel node={selectedNode} />
        </div>
        <details className="map-list">
          <summary>Entity list (keyboard and screen reader alternative to the graph)</summary>
          {map ? (
            <EntityList
              map={map}
              showChanges={view.showChanges}
              selected={view.selected}
              onSelect={view.setSelected}
              onToggle={view.toggle}
            />
          ) : (
            <p className="map-fine">{resource.phase === 'loading' ? 'Loading entities...' : 'No entities. Choose a seed.'}</p>
          )}
        </details>
        <TagPatterns tagIds={legend.map((entry) => entry.tagId)} />
      </div>
    </TagLooksContext.Provider>
  );
}

export default MapPage;
