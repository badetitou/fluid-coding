import { z } from 'zod';
import { forgeCheckSchema, forgeReviewStateSchema } from './forge';

// Wire shape owned by `fluid-core` (`tasks/pull_requests.rs`); validated at the web boundary.

/** Aggregated CI state of one request. `none` means the request has no checks at all. */
export const checksStateSchema = z.enum(['success', 'failure', 'pending', 'none']);
export type ChecksState = z.infer<typeof checksStateSchema>;

export const pullRequestChecksSchema = z.object({
  state: checksStateSchema,
  items: z.array(forgeCheckSchema).default([]),
});
export type PullRequestChecks = z.infer<typeof pullRequestChecksSchema>;

export const linkedPullRequestSchema = z.object({
  number: z.number().int().nonnegative(),
  title: z.string(),
  state: forgeReviewStateSchema,
  draft: z.boolean().default(false),
  conflicting: z.boolean().default(false),
  url: z.string(),
  checks: pullRequestChecksSchema,
});
export type LinkedPullRequest = z.infer<typeof linkedPullRequestSchema>;

/** `GET /api/tasks/{key}/pull-requests`. An empty list means no linked request. */
export const taskPullRequestsSchema = z.object({
  pullRequests: z.array(linkedPullRequestSchema).default([]),
});
export type TaskPullRequests = z.infer<typeof taskPullRequestsSchema>;
