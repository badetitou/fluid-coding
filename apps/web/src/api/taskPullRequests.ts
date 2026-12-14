import {
  openedPullRequestSchema,
  pullRequestOfferSchema,
  taskPath,
  taskPullRequestsSchema,
  type OpenedPullRequest,
  type PullRequestOffer,
  type TaskPullRequests,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

/** Requests linked to a GitHub task, with their checks. Mock mode has no forge, so none are linked. */
export function taskPullRequests(key: string): Promise<TaskPullRequests> {
  if (apiMode === 'mock') return Promise.resolve({ pullRequests: [] });
  return getJson<unknown>(`/tasks/${taskPath(key)}/pull-requests`).then((value) =>
    taskPullRequestsSchema.parse(value),
  );
}

/** The forge with a connected account for this task's project; null means the bar merges locally. */
export function pullRequestOffer(key: string): Promise<PullRequestOffer> {
  if (apiMode === 'mock') return Promise.resolve({ provider: null, existing: null });
  return getJson<unknown>(`/tasks/${taskPath(key)}/pull-request`).then((value) => pullRequestOfferSchema.parse(value));
}

/** Pushes the task branch and opens the request on the forge; the task stays in review. */
export function openPullRequest(key: string): Promise<OpenedPullRequest> {
  if (apiMode === 'mock') return Promise.reject(new Error('Opening a pull request needs the fluid server.'));
  return sendJson<unknown>(`/tasks/${taskPath(key)}/pull-request`, 'POST', {}).then((value) =>
    openedPullRequestSchema.parse(value),
  );
}
