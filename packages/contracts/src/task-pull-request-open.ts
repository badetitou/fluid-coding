import { z } from 'zod';

// Wire shapes owned by `fluid-core` (`tasks/pull_request_open.rs`); validated at the web boundary.

const providerSchema = z.enum(['github', 'gitlab']);

/** Where a request that already exists stands; `draft` is an open request not yet ready for review. */
export const existingPullRequestSchema = z.object({
  number: z.number().int().positive(),
  url: z.string().url(),
  state: z.enum(['open', 'draft', 'merged', 'closed']),
});
export type ExistingPullRequest = z.infer<typeof existingPullRequestSchema>;

/**
 * `GET /api/tasks/{key}/pull-request`: the forge with a connected account, or null (merge locally),
 * and the request already open for the branch, or null when there is none (or the forge cannot say).
 */
export const pullRequestOfferSchema = z.object({
  provider: providerSchema.nullable().default(null),
  existing: existingPullRequestSchema.nullable().default(null),
});
export type PullRequestOffer = z.infer<typeof pullRequestOfferSchema>;

/** `POST /api/tasks/{key}/pull-request`: the request the forge created. */
export const openedPullRequestSchema = z.object({
  provider: providerSchema,
  number: z.number().int().positive(),
  url: z.string().url(),
});
export type OpenedPullRequest = z.infer<typeof openedPullRequestSchema>;
