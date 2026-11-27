/** Refresh state of the task board: one re-fetch of the tasks API at a time. Pure, no React. */
export interface TaskRefreshState {
  loading: boolean;
  error: string | null;
}

export type TaskRefreshEvent = { type: 'started' } | { type: 'succeeded' } | { type: 'failed'; message: string };

/** The board loads once on mount, so it starts loading. */
export const initialTaskRefreshState: TaskRefreshState = { loading: true, error: null };

export function reduceTaskRefresh(state: TaskRefreshState, event: TaskRefreshEvent): TaskRefreshState {
  switch (event.type) {
    case 'started':
      return { loading: true, error: null };
    case 'succeeded':
      return { loading: false, error: null };
    case 'failed':
      // The caller keeps the last successfully loaded tasks; this only records why the reload failed.
      return { loading: false, error: event.message.trim() || 'failed to load tasks' };
  }
}

/** The Refresh button is disabled while a request is in flight, so clicks cannot stack. */
export function refreshButtonState(state: TaskRefreshState): { disabled: boolean; busy: boolean; label: string } {
  return state.loading
    ? { disabled: true, busy: true, label: 'Refreshing…' }
    : { disabled: false, busy: false, label: 'Refresh' };
}
