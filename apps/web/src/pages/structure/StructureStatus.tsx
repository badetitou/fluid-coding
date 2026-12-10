import { Button } from '@/components/ui/button';
import { EmptyState } from '../../components/EmptyState';
import type { Resource } from './useStructureResource';

interface StatusProps {
  resource: Resource<{ state: 'indexing' | 'ready' | 'unsupported' | 'failed'; problem?: { code: string; message: string } | undefined }>;
  onRetry: () => void;
  /** What is being loaded, for the status text: "matrix", "graph". */
  subject: string;
}

function RetryButton({ onRetry }: { onRetry: () => void }) {
  return (
    <Button type="button" variant="outline" size="xs" onClick={onRetry}>
      Try again
    </Button>
  );
}

/** Every state of a Structure route that is not a result: loading, indexing, unsupported, failed, error. */
export function StructureStatus({ resource, onRetry, subject }: StatusProps) {
  switch (resource.phase) {
    case 'loading':
      return <EmptyState role="status" title={`Loading the ${subject}`} detail="Asking the server for the Structure analysis." />;
    case 'indexing':
      return (
        <EmptyState
          role="status"
          title="Building the project Model"
          detail={`Structure waits for the Model, then draws the ${subject}. Checked ${resource.attempt + 1} ${resource.attempt === 0 ? 'time' : 'times'}; checking again shortly.`}
        />
      );
    case 'unsupported':
      return (
        <EmptyState
          role="status"
          title="No supported language"
          detail={resource.data.problem?.message ?? 'The Model holds no language Structure can classify.'}
        />
      );
    case 'failed':
      return (
        <EmptyState
          role="alert"
          title="Structure could not analyse this project"
          detail={`${resource.data.problem?.code ?? 'unknown'}: ${resource.data.problem?.message ?? 'no detail from the server'}`}
          action={<RetryButton onRetry={onRetry} />}
        />
      );
    case 'error':
      return (
        <EmptyState
          role="alert"
          title={`The ${subject} could not load`}
          detail={resource.message}
          action={<RetryButton onRetry={onRetry} />}
        />
      );
    case 'ready':
      // Only reached when a `ready` answer carries no result: the contract promises one.
      return <EmptyState role="alert" title={`The ${subject} came back empty`} detail="The server answered ready without a result." action={<RetryButton onRetry={onRetry} />} />;
  }
}
