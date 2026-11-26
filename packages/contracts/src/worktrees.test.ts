import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { worktreeListSchema } from './worktrees';

const fixture = resolve(
  dirname(fileURLToPath(import.meta.url)),
  '../../../fixtures/contracts/worktrees.json',
);

describe('worktrees fixture', () => {
  it('parses the main checkout, a task worktree and a detached one', () => {
    const list = worktreeListSchema.parse(JSON.parse(readFileSync(fixture, 'utf8')) as unknown);
    expect(list.filter((entry) => entry.isMain)).toHaveLength(1);
    expect(list[1]?.taskKey).toBe('local:16');
    expect(list[2]?.branch).toBeNull();
  });

  it('rejects a negative ahead count', () => {
    expect(
      worktreeListSchema.safeParse([
        { path: '/a', branch: 'x', ahead: -1, isMain: false, taskKey: null },
      ]).success,
    ).toBe(false);
  });
});
