import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { checksStateSchema, taskChecksSchema } from './index';

// Shared with the Rust tests in `fluid-core` (`tasks/pull_requests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, 'task-checks.json'), 'utf8')) as unknown;
}

describe('task checks contract', () => {
  it('parses the shared fixture with one state per task key', () => {
    const parsed = taskChecksSchema.parse(loadFixture());
    expect(parsed.checks).toEqual({
      'github:o/r#1': 'success',
      'github:o/r#2': 'failure',
      'github:o/r#3': 'pending',
      'github:o/r#4': 'none',
    });
    // A task without a linked request has no key at all: no icon, not a pass.
    expect(parsed.checks['github:o/r#5']).toBeUndefined();
  });

  it('defaults to an empty map and rejects unknown states', () => {
    expect(taskChecksSchema.parse({})).toEqual({ checks: {} });
    expect(checksStateSchema.safeParse('green').success).toBe(false);
    expect(taskChecksSchema.safeParse({ checks: { 'github:o/r#1': 'green' } }).success).toBe(false);
  });
});
