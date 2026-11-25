import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { z } from 'zod';
import { githubDevicePollSchema, githubDeviceStartSchema, gitlabDeviceStartSchema } from './forge';
import {
  forgeAccountInputSchema,
  forgeAccountResponseSchema,
  forgeCheckSchema,
  forgeFileChangeSchema,
  forgeManifestSchema,
  forgeRequestSchema,
  forgeResponseSchema,
  forgeReviewDetailSchema,
  forgeReviewStateSchema,
} from './forge';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const forgeFixtureSchema = z.object({
  manifest: forgeManifestSchema,
  accounts: z.array(forgeAccountResponseSchema),
  detail: forgeReviewDetailSchema,
  requests: z.array(forgeRequestSchema),
  responses: z.array(forgeResponseSchema),
});

function loadFixture(): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, 'forge.json'), 'utf8')) as unknown;
}

const plainAccount = {
  id: 'acct-gh',
  kind: 'github' as const,
  label: 'GitHub',
  username: 'octocat',
  authMethod: 'pat' as const,
  scopes: ['repo'],
};

describe('forge shared fixture', () => {
  it('parses the account, review, manifest, requests and responses', () => {
    const fixture = forgeFixtureSchema.parse(loadFixture());
    expect(fixture.manifest.permissions).toEqual(['network:out', 'forge:read']);
    expect(fixture.manifest.kind).toBe('forge');
    expect(fixture.accounts[1]?.baseUrl).toBe('https://gitlab.example.com');
    expect(fixture.detail.summary.id).toBe('github:badetitou/fluid#8');
    expect(fixture.detail.summary.accountId).toBe('acct-gh');
    expect(fixture.detail.checks[1]?.status).toBe('pending');
    expect(fixture.requests).toHaveLength(6);
    expect(fixture.responses.map((response) => response.kind)).toEqual([
      'accounts',
      'account',
      'removed',
      'reviews',
      'review',
    ]);
  });

  it('round-trips without changing wire names or values', () => {
    const parsed = forgeFixtureSchema.parse(loadFixture());
    const again = forgeFixtureSchema.parse(JSON.parse(JSON.stringify(parsed)) as unknown);
    expect(again).toEqual(parsed);
  });
});

describe('forge account secrets', () => {
  it('accepts a token only on add-account input', () => {
    const request = forgeRequestSchema.parse({
      kind: 'addAccount',
      input: { ...plainAccount, token: 'glpat-12345678' },
    });
    expect(request.kind).toBe('addAccount');
    expect(forgeAccountInputSchema.safeParse({ ...plainAccount, token: 'short' }).success).toBe(
      false,
    );
    expect(forgeAccountInputSchema.safeParse(plainAccount).success).toBe(false);
  });

  it('rejects any account response object containing a token field', () => {
    const leaked = { ...plainAccount, token: 'ghp_12345678' };
    expect(forgeAccountResponseSchema.safeParse(leaked).success).toBe(false);
    expect(forgeResponseSchema.safeParse({ kind: 'account', account: leaked }).success).toBe(false);
    expect(forgeResponseSchema.safeParse({ kind: 'accounts', accounts: [leaked] }).success).toBe(
      false,
    );
    const parsed = forgeAccountResponseSchema.parse(plainAccount) as Record<string, unknown>;
    expect(parsed.token).toBeUndefined();
  });
});

describe('forge wire validation', () => {
  it('accepts canonical ids but rejects unknown discriminators and statuses', () => {
    expect(forgeReviewStateSchema.parse('open')).toBe('open');
    expect(forgeReviewStateSchema.safeParse('in_review').success).toBe(false);
    expect(
      forgeRequestSchema.safeParse({ kind: 'postComment', accountId: 'acct-gh' }).success,
    ).toBe(false);
    expect(
      forgeResponseSchema.safeParse({ kind: 'review', review: { summary: {} } }).success,
    ).toBe(false);
  });

  it('validates file and check statuses plus self-hosted URL rules', () => {
    expect(
      forgeFileChangeSchema.parse({ path: 'a.rs', status: 'removed', additions: 0, deletions: 1 })
        .patch,
    ).toBeUndefined();
    expect(
      forgeCheckSchema.safeParse({ name: 'ci', status: 'skipped' }).success,
    ).toBe(false);
    expect(
      forgeAccountResponseSchema.safeParse({
        ...plainAccount,
        baseUrl: 'http://gitlab.example.com',
      }).success,
    ).toBe(false);
    expect(
      forgeAccountResponseSchema.safeParse({
        ...plainAccount,
        baseUrl: 'http://localhost:8080',
      }).success,
    ).toBe(true);
    expect(
      forgeAccountResponseSchema.safeParse({
        ...plainAccount,
        kind: 'github',
        baseUrl: 'https://github.com',
      }).success,
    ).toBe(false);
    expect(
      forgeAccountResponseSchema.safeParse({
        ...plainAccount,
        kind: 'github',
        baseUrl: 'https://ghe.example.com',
      }).success,
    ).toBe(true);
  });

  it('accepts only forge manifests with explicit forge permissions', () => {
    const manifest = forgeFixtureSchema.parse(loadFixture()).manifest;
    expect(forgeManifestSchema.safeParse({ ...manifest, kind: 'agent' }).success).toBe(false);
    expect(
      forgeManifestSchema.safeParse({ ...manifest, permissions: ['files:all'] }).success,
    ).toBe(false);
  });
});

describe('GitHub device flow contracts', () => {
  it('parses a start response and a pending poll', () => {
    const start = githubDeviceStartSchema.parse({
      id: 'h1',
      userCode: 'ABCD-1234',
      verificationUri: 'https://github.com/login/device',
      expiresIn: 900,
      interval: 5,
    });
    expect(start.userCode).toBe('ABCD-1234');
    const poll = githubDevicePollSchema.parse({ status: 'pending', interval: 10, account: null });
    expect(poll.interval).toBe(10);
  });

  it('rejects a done poll that smuggles a token', () => {
    const result = githubDevicePollSchema.safeParse({
      status: 'done',
      interval: null,
      account: {
        id: 'acct-gh-1',
        kind: 'github',
        label: 'GitHub',
        username: 'alice',
        authMethod: 'oauth_device',
        scopes: ['repo'],
        token: 'gho_secret',
      },
    });
    expect(result.success).toBe(false);
  });
});

it('shares the safe device response shape with GitLab', () => {
  expect(gitlabDeviceStartSchema.parse({
    id: 'gl1', userCode: 'ABCD1234', verificationUri: 'https://gitlab.com/oauth/device',
    expiresIn: 300, interval: 5,
  }).id).toBe('gl1');
});
