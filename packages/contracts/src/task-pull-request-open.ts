import { z } from 'zod';

// Wire shapes owned by `fluid-core` (`tasks/pull_request_open.rs`); validated at the web boundary.

const providerSchema = z.enum(['github', 'gitlab']);

/** `GET /api/tasks/{key}/pull-request`: the forge with a connected account, or null (merge locally). */
export const pullRequestOfferSchema = z.object({
  provider: providerSchema.nullable().default(null),
});
export type PullRequestOffer = z.infer<typeof pullRequestOfferSchema>;

/** `POST /api/tasks/{key}/pull-request`: the request the forge created. */
export const openedPullRequestSchema = z.object({
  provider: providerSchema,
  number: z.number().int().positive(),
  url: z.string().url(),
});
export type OpenedPullRequest = z.infer<typeof openedPullRequestSchema>;
