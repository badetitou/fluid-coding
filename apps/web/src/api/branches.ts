import {
  branchDeletedSchema,
  branchDeletePreviewSchema,
  type BranchDeleted,
  type BranchDeletePreview,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

const emptyPreview = (branch: string): BranchDeletePreview => ({
  branch,
  worktreePath: null,
  uncommitted: [],
  uncommittedCount: 0,
  unmerged: [],
  unmergedCount: 0,
});

/** Validated seam for deleting a local branch and its worktree; the remote is never touched. */
export const branchesApi = {
  deletePreview(branch: string): Promise<BranchDeletePreview> {
    if (apiMode === 'mock') return Promise.resolve(emptyPreview(branch));
    return getJson<unknown>(`/branches/delete-preview?branch=${encodeURIComponent(branch)}`).then(
      (value) => branchDeletePreviewSchema.parse(value),
    );
  },

  delete(branch: string): Promise<BranchDeleted> {
    if (apiMode === 'mock') return Promise.resolve({ branch, worktreeRemoved: false });
    return sendJson<unknown>('/branches/delete', 'POST', { branch }).then((value) =>
      branchDeletedSchema.parse(value),
    );
  },
};
