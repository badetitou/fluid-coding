import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { branchDeletePreviewSchema, branchDeletedSchema } from './branches';

const fixture = JSON.parse(
  readFileSync(
    resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/branch-delete.json'),
    'utf8',
  ),
) as { preview: unknown; deleted: unknown };

describe('branch delete contracts', () => {
  it('parses the preview fixture with its counts', () => {
    const preview = branchDeletePreviewSchema.parse(fixture.preview);
    expect(preview.uncommittedCount).toBe(2);
    expect(preview.unmerged).toHaveLength(2);
  });

  it('parses the deleted fixture', () => {
    expect(branchDeletedSchema.parse(fixture.deleted).worktreeRemoved).toBe(true);
  });

  it('accepts a branch with no worktree and nothing unmerged', () => {
    expect(
      branchDeletePreviewSchema.parse({
        branch: 'spike',
        worktreePath: null,
        uncommitted: [],
        uncommittedCount: 0,
        unmerged: [],
        unmergedCount: 0,
      }).worktreePath,
    ).toBeNull();
  });

  it('rejects a negative count', () => {
    expect(
      branchDeletePreviewSchema.safeParse({ ...(fixture.preview as object), unmergedCount: -1 })
        .success,
    ).toBe(false);
  });
});
