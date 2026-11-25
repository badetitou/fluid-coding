import { describe, expect, it } from 'vitest';
import {
  applyEditRequestSchema,
  applyEditResultSchema,
  checkpointListSchema,
  editListSchema,
  filePatchSchema,
  patchProposalSchema,
  restoreCheckpointResultSchema,
  trustModeSchema,
} from './index';

const proposal = {
  id: 'edit-1',
  taskKey: 'local:12',
  summary: 'Rename a helper',
  files: [
    {
      path: 'src/model.ts',
      hunks: [{ oldStart: 1, oldLines: ['export const a = 1;'], newLines: ['export const a = 2;'] }],
    },
  ],
};

describe('patchProposalSchema', () => {
  it('parses a valid proposal and applies wire defaults', () => {
    const parsed = patchProposalSchema.parse({
      ...proposal,
      id: undefined,
      files: [{ ...proposal.files[0], hunks: [{ oldStart: 3 }] }],
    });
    expect(parsed.id).toBe('');
    expect(parsed.files[0]?.hunks[0]?.oldLines).toEqual([]);
    expect(parsed.files[0]?.hunks[0]?.newLines).toEqual([]);
    expect(parsed.files[0]?.after).toBeUndefined();
    expect(parsed.baseCheckpoint).toBeUndefined();
  });

  it('rejects a blank summary, path or empty file list', () => {
    expect(patchProposalSchema.safeParse({ ...proposal, summary: '' }).success).toBe(false);
    expect(filePatchSchema.safeParse({ path: '', hunks: [] }).success).toBe(false);
    expect(patchProposalSchema.safeParse({ ...proposal, files: [] }).success).toBe(false);
  });

  it('lists proposals with the same shape', () => {
    expect(editListSchema.parse([proposal])[0]?.taskKey).toBe('local:12');
  });
});

describe('edit request and response schemas', () => {
  it('defaults trust to propose and accepts snake_case modes', () => {
    expect(applyEditRequestSchema.parse({}).trust).toBe('propose');
    expect(trustModeSchema.parse('auto')).toBe('auto');
    expect(applyEditRequestSchema.parse({ trust: 'edit' }).trust).toBe('edit');
    expect(applyEditRequestSchema.safeParse({ trust: 'Edit' }).success).toBe(false);
  });

  it('parses apply, checkpoint and restore responses', () => {
    expect(
      applyEditResultSchema.parse({ checkpointId: 'checkpoint-1', files: ['src/model.ts'] }).files,
    ).toEqual(['src/model.ts']);
    expect(
      checkpointListSchema.parse([
        { id: 'checkpoint-1', label: 'before edit-1', createdAt: '2026-11-25T12:00:00Z', files: ['src/model.ts'] },
      ])[0]?.label,
    ).toBe('before edit-1');
    expect(restoreCheckpointResultSchema.parse({ restored: ['src/model.ts'] }).restored).toEqual([
      'src/model.ts',
    ]);
  });
});
