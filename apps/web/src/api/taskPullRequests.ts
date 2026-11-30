import { taskPath, taskPullRequestsSchema, type TaskPullRequests } from '@fluid-coding/contracts';
import { apiMode, getJson } from './client';

/** Requests linked to a GitHub task, with their checks. Mock mode has no forge, so none are linked. */
export function taskPullRequests(key: string): Promise<TaskPullRequests> {
  if (apiMode === 'mock') return Promise.resolve({ pullRequests: [] });
  return getJson<unknown>(`/tasks/${taskPath(key)}/pull-requests`).then((value) =>
    taskPullRequestsSchema.parse(value),
  );
}
