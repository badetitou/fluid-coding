import { taskQuery, taskSchema, type Task, type TaskDraft } from '@fluid-coding/contracts';

export type TaskQueryParams = Parameters<typeof taskQuery>[0];

/** Mock-mode equivalent of the server's task query. */
export function filterTasks(tasks: readonly Task[], query: TaskQueryParams): Task[] {
  let result = [...tasks];
  if (query.source) result = result.filter((task) => task.source === query.source);
  // Like the server: archived tasks only show when the query names the status.
  result = query.statuses?.length
    ? result.filter((task) => query.statuses?.includes(task.status))
    : result.filter((task) => task.status !== 'archived');
  if (query.labels?.length) {
    result = result.filter((task) => query.labels?.some((label) => task.labels.includes(label)));
  }
  if (query.search) {
    const needle = query.search.toLowerCase();
    result = result.filter(
      (task) => task.title.toLowerCase().includes(needle) || task.body.toLowerCase().includes(needle),
    );
  }
  return result;
}

/** Mock mode has no forge accounts: `auto` always lands on the local kanban. */
export function buildLocalTask(draft: TaskDraft, existing: readonly Task[], now: string): Task {
  const number =
    Math.max(
      0,
      ...existing.filter((task) => task.source === 'local' && task.number).map((task) => task.number ?? 0),
    ) + 1;
  return taskSchema.parse({
    ...draft,
    source: 'local',
    version: 1,
    key: `local:${number}`,
    number,
    status: 'todo',
    children: [],
    assignees: [],
    createdAt: now,
    updatedAt: now,
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
  });
}
