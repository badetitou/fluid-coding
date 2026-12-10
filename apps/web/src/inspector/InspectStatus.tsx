import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { EmptyState } from '../components/EmptyState';
import type { ErrorInfo } from './model';

/** Skeleton lines while the answer loads; the header already shows the key. */
export function InspectSkeleton() {
  return (
    <div className="grid gap-2" role="status" aria-label="Loading the entity">
      <Skeleton className="h-2.5 w-[90%]" />
      <Skeleton className="h-2.5 w-[70%]" />
      <Skeleton className="h-2.5 w-[80%]" />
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
      action={info.kind === 'not_found' ? undefined : <Button type="button" variant="outline" size="sm" onClick={onRetry}>Try again</Button>}
    />
  );
}
