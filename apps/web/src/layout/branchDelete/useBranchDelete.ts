import { useState } from 'react';
import type { BranchDeletePreview } from '@fluid-coding/contracts';
import { branchesApi } from '../../api/branches';
import { settingsApi } from '../../api/settings';
import { errorMessage } from '../../lib/agentWorkbench';
import { needsConfirmation } from './model';

/** A deletion waiting on the user's confirmation; the preview fills in once it has loaded. */
export interface PendingDelete {
  branch: string;
  preview: BranchDeletePreview | null;
  previewError: string | null;
}

export interface BranchDeleteFlow {
  pending: PendingDelete | null;
  /** The branch being deleted right now, if any. */
  deleting: string | null;
  error: string | null;
  request(branch: string): void;
  confirm(): void;
  cancel(): void;
}

/**
 * Deletes a branch from the selector. The General setting decides whether the user confirms first;
 * the server does the git work and reports refusals and failures, which surface in `error`.
 */
export function useBranchDelete(onDeleted: () => Promise<void>): BranchDeleteFlow {
  const [pending, setPending] = useState<PendingDelete | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const remove = async (branch: string) => {
    setDeleting(branch);
    setError(null);
    try {
      await branchesApi.delete(branch);
      setPending(null);
      await onDeleted();
    } catch (reason: unknown) {
      setPending(null);
      setError(errorMessage(reason));
    } finally {
      setDeleting(null);
    }
  };

  const request = async (branch: string) => {
    setError(null);
    let settings;
    try {
      settings = await settingsApi.general();
    } catch (reason: unknown) {
      setError(errorMessage(reason));
      return;
    }
    if (!needsConfirmation(settings)) {
      await remove(branch);
      return;
    }
    setPending({ branch, preview: null, previewError: null });
    try {
      const preview = await branchesApi.deletePreview(branch);
      setPending((current) => (current?.branch === branch ? { ...current, preview } : current));
    } catch (reason: unknown) {
      const message = errorMessage(reason);
      setPending((current) =>
        current?.branch === branch ? { ...current, previewError: message } : current,
      );
    }
  };

  return {
    pending,
    deleting,
    error,
    request: (branch) => void request(branch),
    confirm: () => {
      if (pending) void remove(pending.branch);
    },
    cancel: () => setPending(null),
  };
}
