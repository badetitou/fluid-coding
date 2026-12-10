import { CircleAlert, LoaderCircle, RefreshCw } from 'lucide-react';
import { Alert, AlertDescription } from './ui/alert';
import { Button } from './ui/button';
import { refreshButtonState, type TaskRefreshState } from '../pages/tasks/model';

interface TaskRefreshButtonProps {
  state: TaskRefreshState;
  onRefresh: () => void;
}

/** Re-fetches the whole board from the tasks API; it never re-scans project files. */
export function TaskRefreshButton({ state, onRefresh }: TaskRefreshButtonProps) {
  const button = refreshButtonState(state);
  return (
    <Button
      variant="outline"
      aria-label="Refresh tasks"
      aria-busy={button.busy}
      disabled={button.disabled}
      onClick={onRefresh}
    >
      <RefreshCw className={button.busy ? 'animate-spin motion-reduce:animate-none' : undefined} />
      {button.label}
    </Button>
  );
}

interface TaskRefreshStatusProps {
  state: TaskRefreshState;
}

/** Loading indicator while a reload is in flight, and an inline error that keeps the last loaded tasks. */
export function TaskRefreshStatus({ state }: TaskRefreshStatusProps) {
  if (state.error) {
    return (
      <Alert variant="destructive" className="border-destructive/45 px-3 py-2">
        <CircleAlert />
        <AlertDescription className="text-destructive">
          Could not refresh tasks: {state.error}. The last loaded tasks are still shown.
        </AlertDescription>
      </Alert>
    );
  }
  if (!state.loading) return null;
  return (
    <p className="m-0 flex items-center gap-2 text-sm text-muted-foreground" role="status">
      <LoaderCircle className="size-3.5 animate-spin motion-reduce:animate-none" aria-hidden="true" />
      Loading tasks…
    </p>
  );
}
