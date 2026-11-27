import { z } from 'zod';
import { pluginManifestSchema } from './agents';

// Mirrors fluid_core::plugins::forge. Rust owns the wire shape; zod validates untrusted
// HTTP/CLI input at the boundary. A token is accepted only in an add-account request.

const nonBlank = z.string().refine((value) => value.trim().length > 0, 'must not be blank');
const unique = <T>(values: readonly T[]): boolean => new Set(values).size === values.length;

export const forgeKindSchema = z.enum(['github', 'gitlab']);
export type ForgeKind = z.infer<typeof forgeKindSchema>;

export const forgeAuthMethodSchema = z.enum(['pat', 'oauth_device']);
export type ForgeAuthMethod = z.infer<typeof forgeAuthMethodSchema>;

export const forgeReviewStateSchema = z.enum(['open', 'merged', 'closed']);
export type ForgeReviewState = z.infer<typeof forgeReviewStateSchema>;

export const forgeFileStatusSchema = z.enum(['added', 'modified', 'removed', 'renamed']);
export type ForgeFileStatus = z.infer<typeof forgeFileStatusSchema>;

export const forgeCheckStatusSchema = z.enum(['passed', 'failed', 'pending', 'unknown']);
export type ForgeCheckStatus = z.infer<typeof forgeCheckStatusSchema>;

/** Shared with core: https everywhere, http only on localhost test setups, GHE override for GitHub. */
function validBaseUrl(kind: ForgeKind, value: string | null | undefined): boolean {
  if (value == null) return true;
  if (value.trim() !== value || /\s/.test(value)) return false;
  const match = /^(https?):\/\/([^/?#]+)/.exec(value);
  if (!match) return false;
  const authority = match[2] ?? '';
  if (!authority || authority.includes('@')) return false;
  const host = (authority.split(':')[0] ?? '').toLowerCase();
  if (!host) return false;
  const port = authority.split(':')[1];
  if (port !== undefined && !/^\d+$/.test(port)) return false;
  const local = host === 'localhost' || host === '127.0.0.1';
  if (match[1] !== 'https' && !local) return false;
  if (kind === 'github' && !local && (host === 'github.com' || host.endsWith('.github.com'))) {
    return false;
  }
  return true;
}

/**
 * A connected account. Mirrors the Rust `ForgeAccount`: no token field, safe to send to the web
 * layer. Secrets live in the server secret store.
 */
export const forgeAccountSchema = z
  .object({
    id: nonBlank,
    kind: forgeKindSchema,
    label: nonBlank,
    baseUrl: z.string().nullable().optional(),
    username: nonBlank,
    authMethod: forgeAuthMethodSchema,
    scopes: z.array(z.string()).default([]),
  })
  .refine((account) => validBaseUrl(account.kind, account.baseUrl), {
    message: 'invalid baseUrl for this forge kind',
    path: ['baseUrl'],
  });
export type ForgeAccount = z.infer<typeof forgeAccountSchema>;

/** Defence in depth: parse the *raw* value before zod strips unknown keys. */
const noTokenField = z.unknown().refine(
  (value) =>
    !(typeof value === 'object' && value !== null && !Array.isArray(value) && 'token' in value),
  'account responses must not contain a token field',
);

export const forgeAccountResponseSchema = z.intersection(noTokenField, forgeAccountSchema);
export type ForgeAccountResponse = z.infer<typeof forgeAccountResponseSchema>;

/** Token-bearing input: the only shape allowed to carry a token over the wire. */
export const forgeAccountInputSchema = z
  .object({
    kind: forgeKindSchema,
    label: nonBlank,
    baseUrl: z.string().nullable().optional(),
    username: nonBlank,
    token: z.string().min(8),
    scopes: z.array(z.string()).default([]),
  })
  .refine((input) => validBaseUrl(input.kind, input.baseUrl), {
    message: 'invalid baseUrl for this forge kind',
    path: ['baseUrl'],
  });
export type ForgeAccountInput = z.infer<typeof forgeAccountInputSchema>;

export const forgeReviewSummarySchema = z.object({
  id: nonBlank,
  accountId: nonBlank,
  kind: forgeKindSchema,
  title: z.string(),
  author: z.string(),
  state: forgeReviewStateSchema,
  sourceBranch: z.string(),
  targetBranch: z.string(),
  draft: z.boolean().default(false),
  url: z.string(),
  updatedAt: z.string(),
});
export type ForgeReviewSummary = z.infer<typeof forgeReviewSummarySchema>;

export const forgeFileChangeSchema = z.object({
  path: nonBlank,
  status: forgeFileStatusSchema,
  additions: z.number().int().nonnegative(),
  deletions: z.number().int().nonnegative(),
  patch: z.string().optional(),
});
export type ForgeFileChange = z.infer<typeof forgeFileChangeSchema>;

export const forgeCommitSchema = z.object({
  sha: nonBlank,
  message: z.string(),
  author: z.string(),
});
export type ForgeCommit = z.infer<typeof forgeCommitSchema>;

export const forgeCheckSchema = z.object({
  name: nonBlank,
  status: forgeCheckStatusSchema,
  url: z.string().optional(),
});
export type ForgeCheck = z.infer<typeof forgeCheckSchema>;

export const forgeReviewDetailSchema = z.object({
  summary: forgeReviewSummarySchema,
  body: z.string(),
  files: z.array(forgeFileChangeSchema).default([]),
  commits: z.array(forgeCommitSchema).default([]),
  checks: z.array(forgeCheckSchema).default([]),
});
export type ForgeReviewDetail = z.infer<typeof forgeReviewDetailSchema>;

export const forgeRequestSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('listAccounts') }),
  z.object({ kind: z.literal('addAccount'), input: forgeAccountInputSchema }),
  z.object({ kind: z.literal('removeAccount'), id: nonBlank }),
  z.object({
    kind: z.literal('listReviews'),
    accountId: nonBlank,
    state: forgeReviewStateSchema.nullable().optional(),
  }),
  z.object({ kind: z.literal('getReview'), accountId: nonBlank, id: nonBlank }),
]);
export type ForgeRequest = z.infer<typeof forgeRequestSchema>;

export const forgeResponseSchema = z.discriminatedUnion('kind', [
  z.object({ kind: z.literal('accounts'), accounts: z.array(forgeAccountResponseSchema) }),
  z.object({ kind: z.literal('account'), account: forgeAccountResponseSchema }),
  z.object({ kind: z.literal('removed'), id: nonBlank }),
  z.object({ kind: z.literal('reviews'), reviews: z.array(forgeReviewSummarySchema) }),
  z.object({ kind: z.literal('review'), review: forgeReviewDetailSchema }),
]);
export type ForgeResponse = z.infer<typeof forgeResponseSchema>;

export const forgePermissionSchema = z.enum(['network:out', 'forge:read', 'forge:write']);
export type ForgePermission = z.infer<typeof forgePermissionSchema>;

/** Extends the generic manifest with the forge kind and its explicit permissions. */
export const forgeManifestSchema = pluginManifestSchema.extend({
  kind: z.literal('forge'),
  permissions: z
    .array(forgePermissionSchema)
    .refine(unique, 'must not grant the same permission twice'),
});
export type ForgeManifest = z.infer<typeof forgeManifestSchema>;

/** `POST /api/forge/github/device`: the code the user types on GitHub, and a handle to poll with. */
export const githubDeviceStartSchema = z.object({
  id: nonBlank,
  userCode: nonBlank,
  verificationUri: nonBlank,
  expiresIn: z.number().int().positive(),
  interval: z.number().int().positive(),
});
export type GitHubDeviceStart = z.infer<typeof githubDeviceStartSchema>;

/** `POST /api/forge/github/device/{id}`: `pending` keeps polling; `done` carries the account, never a token. */
export const githubDevicePollSchema = z.object({
  status: z.enum(['pending', 'done', 'denied', 'expired']),
  interval: z.number().int().positive().nullable(),
  account: forgeAccountResponseSchema.nullable(),
});
export type GitHubDevicePoll = z.infer<typeof githubDevicePollSchema>;

/** GitLab uses the same RFC 8628 response shape as GitHub's device flow. */
export const gitlabDeviceStartSchema = githubDeviceStartSchema;
export const gitlabDevicePollSchema = githubDevicePollSchema;
export type GitLabDeviceStart = z.infer<typeof gitlabDeviceStartSchema>;
export type GitLabDevicePoll = z.infer<typeof gitlabDevicePollSchema>;
