import { Button } from '@/components/ui/button';
import { EmptyState } from '../../components/EmptyState';
import { problemLine } from './model';
import type { PluginResource } from './usePluginResult';

interface StatusProps {
  resource: PluginResource;
  onRetry: () => void;
}

function Retry({ onRetry }: { onRetry: () => void }) {
  return (
    <Button type="button" variant="outline" size="xs" onClick={onRetry}>
      Try again
    </Button>
  );
}

/**
 * Every state of a plugin result that is not data: loading, indexing, unsupported, failed, error. The
 * page header already names the tab, so the messages speak of "the analysis".
 */
export function PluginResultStatus({ resource, onRetry }: StatusProps) {
  switch (resource.phase) {
    case 'loading':
      return <EmptyState role="status" title="Running the analysis" detail="Asking the plugin. A plugin that is slow can take a few seconds." />;
    case 'indexing':
      return (
        <EmptyState
          role="status"
          title="Building the project Model"
          detail={`The analysis waits for the Model, then runs. Checked ${resource.attempt + 1} ${resource.attempt === 0 ? 'time' : 'times'}; checking again shortly.`}
        />
      );
    case 'unsupported':
      return (
        <EmptyState
          role="status"
          title="This analysis does not support the project"
          detail={problemLine(resource.data.problem, 'The plugin answered unsupported and gave no reason.')}
        />
      );
    case 'failed':
      return (
        <EmptyState
          role="alert"
          title="The analysis failed"
          detail={problemLine(resource.data.problem, 'The plugin reported a failure and gave no message.')}
          action={<Retry onRetry={onRetry} />}
        />
      );
    case 'error':
      return <EmptyState role="alert" title="The result could not load" detail={resource.message} action={<Retry onRetry={onRetry} />} />;
    case 'ready':
      // The page draws a ready answer itself; this only guards a caller that asks anyway.
      return <EmptyState role="status" title="The result is ready" />;
  }
}
