import { describe, expect, it } from 'vitest';
import { archiveTaskResponseSchema, branchCleanupSchema } from './tasks';

const task = {
  version: 1,
  key: 'github:o/r#7',
  source: 'github',
  number: 7,
  title: 'Fix it',
  status: 'done',
  branch: '7-fix',
  createdAt: '2026-12-01T00:00:00Z',
  updatedAt: '2026-12-01T00:00:00Z',
};

describe('branch cleanup on archive (#391)', () => {
  it('accepts the three cleanup outcomes the server sends', () => {
    expect(branchCleanupSchema.parse({ kind: 'removed', branch: '7-fix' }).kind).toBe('removed');
    expect(
      branchCleanupSchema.parse({ kind: 'kept', branch: '7-fix', reasons: ['not merged'] }).kind,
    ).toBe('kept');
    expect(
      branchCleanupSchema.parse({ kind: 'failed', branch: '7-fix', message: 'git failed' }).kind,
    ).toBe('failed');
  });

  it('rejects an unknown cleanup kind', () => {
    expect(branchCleanupSchema.safeParse({ kind: 'deleted', branch: '7-fix' }).success).toBe(false);
  });

  it('reads the archive response as a task plus a nullable cleanup', () => {
    const parsed = archiveTaskResponseSchema.parse({ task, branchCleanup: null });
    expect(parsed.task.key).toBe('github:o/r#7');
    expect(parsed.branchCleanup).toBeNull();
  });
});
