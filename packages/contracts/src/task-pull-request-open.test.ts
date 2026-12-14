import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { openedPullRequestSchema, pullRequestOfferSchema } from './task-pull-request-open';

// Shared with the Rust tests in `fluid-core` (`tasks/pull_request_open.rs`): same file.
const path = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/task-pull-request-open.json');
const fixture = JSON.parse(readFileSync(path, 'utf8')) as Record<string, unknown>;

describe('task pull request open contract', () => {
  it('parses the shared fixture', () => {
    expect(pullRequestOfferSchema.parse(fixture.offer).provider).toBe('github');
    expect(pullRequestOfferSchema.parse(fixture.none).provider).toBeNull();
    expect(pullRequestOfferSchema.parse(fixture.none).existing).toBeNull();
    expect(pullRequestOfferSchema.parse(fixture.existing).existing).toEqual({
      number: 17,
      url: 'https://github.com/badetitou/fluid/pull/17',
      state: 'draft',
    });
    expect(openedPullRequestSchema.parse(fixture.opened).number).toBe(21);
  });

  it('defaults to no forge when the provider is absent', () => {
    expect(pullRequestOfferSchema.parse({})).toEqual({ provider: null, existing: null });
  });
});
