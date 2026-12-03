import { EmptyState } from '../../components/EmptyState';
import type { GraphFailure } from './model';

export function GraphLoading() {
  return <EmptyState role="status" title="Reading the code graph" detail="The server builds the graph once per change; the first read can take a moment." />;
}

/** A failed or refused load shows its message and the server's stable code, never a blank tab. */
export function GraphFailureState({ failure }: { failure: GraphFailure }) {
  return (
    <EmptyState
      role="alert"
      title="The code graph is not available"
      detail={failure.message}
      action={failure.code ? <span>Code: <code>{failure.code}</code></span> : undefined}
    />
  );
}

export function GraphEmpty() {
  return <EmptyState title="No entities" detail="The code graph has no entities for this workspace yet." />;
}
