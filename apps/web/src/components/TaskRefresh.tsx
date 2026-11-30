import { refreshButtonState, type TaskRefreshState } from '../pages/tasks/model';

interface TaskRefreshButtonProps {
  state: TaskRefreshState;
  onRefresh: () => void;
}

/** Re-fetches the whole board from the tasks API; it never re-scans project files. */
export function TaskRefreshButton({ state, onRefresh }: TaskRefreshButtonProps) {
  const button = refreshButtonState(state);
  return (
    <button
      type="button"
      className="btn"
      aria-label="Refresh tasks"
      aria-busy={button.busy}
      disabled={button.disabled}
      onClick={onRefresh}
    >
      {button.label}
    </button>
  );
}

interface TaskRefreshStatusProps {
  state: TaskRefreshState;
}

/** Loading indicator while a reload is in flight, and an inline error that keeps the last loaded tasks. */
export function TaskRefreshStatus({ state }: TaskRefreshStatusProps) {
  if (state.error) {
    return (
      <p className="task-error" role="alert">
        Could not refresh tasks: {state.error}. The last loaded tasks are still shown.
      </p>
    );
  }
  if (!state.loading) return null;
  return (
    <p className="task-loading" role="status">
      <span className="now-spinner" aria-hidden="true" />
      Loading tasks…
    </p>
  );
}
