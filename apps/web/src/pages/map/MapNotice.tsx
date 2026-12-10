import { EmptyState } from '../../components/EmptyState';
import type { MapResource } from './useMapResource';
import type { Seed } from './model';

interface NoticeProps {
  resource: MapResource;
  seed: Seed;
  onRetry: () => void;
  onSeedAll: () => void;
}

function Button({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" className="btn btn-small" onClick={onClick}>
      {label}
    </button>
  );
}

/** Every state of the map that is not a map: no seed, loading, indexing, failed, error. */
export function MapNotice({ resource, seed, onRetry, onSeedAll }: NoticeProps) {
  switch (resource.phase) {
    case 'idle':
      return seed === 'changed' ? (
        <EmptyState title="Nothing changed" detail="The current diff touches no crate. Pick another seed to draw the map." action={<Button label="Seed with all workspace crates" onClick={onSeedAll} />} />
      ) : (
        <EmptyState
          title="No seed selected"
          detail="Pick a seed to draw the map. The default seed is every crate of the workspace."
          action={<Button label="Seed with all workspace crates" onClick={onSeedAll} />}
        />
      );
    case 'loading':
      return (
        <div className="map-loading" role="status" aria-live="polite">
          <div className="map-skeleton" aria-hidden="true">
            <i />
            <i />
            <i />
          </div>
          <p>Loading entities, tags and relations...</p>
        </div>
      );
    case 'indexing':
      return (
        <EmptyState
          role="status"
          title="Building the project Model"
          detail={`The map waits for the Model. Checked ${resource.attempt + 1} ${resource.attempt === 0 ? 'time' : 'times'}; checking again shortly.`}
        />
      );
    case 'failed':
      return (
        <EmptyState role="alert" title="Could not load the map" detail={`${resource.code}: ${resource.message}`} action={<Button label="Retry" onClick={onRetry} />} />
      );
    case 'error':
      return <EmptyState role="alert" title="Could not load the map" detail={resource.message} action={<Button label="Retry" onClick={onRetry} />} />;
    case 'ready':
      return <EmptyState title="The map is empty" detail="The server answered without any box for this seed." action={<Button label="Seed with all workspace crates" onClick={onSeedAll} />} />;
  }
}
