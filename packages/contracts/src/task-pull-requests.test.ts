import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { checksStateSchema, linkedPullRequestSchema, taskPullRequestsSchema } from './task-pull-requests';

// Shared with the Rust tests in `fluid-core` (`tasks/pull_requests.rs`): same file, same states.
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, 'task-pull-requests.json'), 'utf8')) as unknown;
}

describe('task pull requests contract', () => {
  it('parses the shared fixture with one state per request', () => {
    const parsed = taskPullRequestsSchema.parse(loadFixture());
    expect(parsed.pullRequests.map((pr) => pr.checks.state)).toEqual(['failure', 'pending', 'none']);
    expect(parsed.pullRequests[1]?.draft).toBe(true);
    expect(parsed.pullRequests.map((pr) => pr.conflicting)).toEqual([true, false, false]);
    expect(parsed.pullRequests[0]?.checks.items.map((item) => item.status)).toEqual(['passed', 'failed']);
  });

  it('defaults to no linked request when the list is absent', () => {
    expect(taskPullRequestsSchema.parse({})).toEqual({ pullRequests: [] });
  });

  it('refuses an unknown aggregated state and an unknown request state', () => {
    expect(checksStateSchema.safeParse('green').success).toBe(false);
    const pr = (taskPullRequestsSchema.parse(loadFixture()).pullRequests[0] ?? {}) as unknown;
    expect(linkedPullRequestSchema.safeParse({ ...(pr as object), state: 'closed_forever' }).success).toBe(false);
  });
});
