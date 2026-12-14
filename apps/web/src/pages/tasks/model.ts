/** Refresh state of the task board: one re-fetch of the tasks API at a time. Pure, no React. */
export interface TaskRefreshState {
  loading: boolean;
  error: string | null;
}

type TaskRefreshEvent = { type: 'started' } | { type: 'succeeded' } | { type: 'failed'; message: string };

/** The board loads once on mount, so it starts loading. */
export const initialTaskRefreshState: TaskRefreshState = { loading: true, error: null };

export function reduceTaskRefresh(_state: TaskRefreshState, event: TaskRefreshEvent): TaskRefreshState {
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

/** The Board link that selects a task's card. */
export function boardHref(taskKey: string): string {
  return `/board?task=${encodeURIComponent(taskKey)}`;
}

/** Reads `?task=`; an empty value is no request. */
export function parseBoardTask(search: string): string | null {
  return new URLSearchParams(search).get('task')?.trim() || null;
}

/** The query string without `?task=`, so a refresh does not re-select the card. */
export function withoutBoardTask(search: string): string {
  const params = new URLSearchParams(search);
  params.delete('task');
  const rest = params.toString();
  return rest ? `?${rest}` : '';
}

/** The requested key when the board holds that task, else null (an unknown or archived key selects nothing). */
export function resolveBoardTask(key: string, tasks: ReadonlyArray<{ key: string }>): string | null {
  return tasks.some((task) => task.key === key) ? key : null;
}
