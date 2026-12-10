import { EmptyState } from '../components/EmptyState';
import type { ErrorInfo } from './model';

/** Skeleton lines while the answer loads; the header already shows the key. */
export function InspectSkeleton() {
  return (
    <div className="insp-skeleton" role="status" aria-label="Loading the entity">
      <span style={{ width: '90%' }} />
      <span style={{ width: '70%' }} />
      <span style={{ width: '80%' }} />
    </div>
  );
}

/** A refused request: not found, the Model indexing or failed, an answer that broke the contract. */
export function InspectError({ info, onRetry }: { info: ErrorInfo; onRetry: () => void }) {
  return (
    <EmptyState
      role={info.auto ? 'status' : 'alert'}
      title={info.title}
      detail={info.detail}
      action={info.kind === 'not_found' ? undefined : <button type="button" className="btn btn-small" onClick={onRetry}>Try again</button>}
    />
  );
}
