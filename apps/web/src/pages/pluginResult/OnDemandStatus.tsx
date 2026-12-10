import { Button } from '@/components/ui/button';
import { EmptyState } from '../../components/EmptyState';
import { canRun, limitsLine, noticeOf, type OnDemandView } from './onDemand';

interface StatusProps {
  view: Exclude<OnDemandView, { phase: 'ready' | 'unsupported' }>;
  onRun: () => void;
  onCancel: () => void;
}

/** The states of an on-demand tab that are not data: loading, idle, running, failed. */
export function OnDemandStatus({ view, onRun, onCancel }: StatusProps) {
  switch (view.phase) {
    case 'loading':
      return <EmptyState role="status" title="Checking the last review" detail="Reading the answer the server kept for this change." />;
    case 'idle': {
      const limits = limitsLine(view.idle);
      return (
        <EmptyState
          title="Not run yet"
          detail={`${noticeOf(view.idle)} It never runs on its own.${limits ? ` Bounds: ${limits}.` : ''}`}
          action={
            <Button type="button" variant="outline" size="xs" onClick={onRun} disabled={!canRun(view.idle)}>
              Run AI review
            </Button>
          }
        />
      );
    }
    case 'running':
      return (
        <EmptyState
          role="status"
          title="The agent is reading the change"
          detail="This can take a few minutes. The agent works from the diff, in an empty folder of its own; fluid writes nothing to your project."
          action={<Button type="button" variant="outline" size="xs" onClick={onCancel}>Cancel</Button>}
        />
      );
    case 'failed':
      return (
        <EmptyState
          role="alert"
          title={view.title}
          detail={view.message}
          action={<Button type="button" variant="outline" size="xs" onClick={onRun}>Try again</Button>}
        />
      );
  }
}
