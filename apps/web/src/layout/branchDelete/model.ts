import type { BranchDeletePreview } from '@fluid-coding/contracts';

/** One titled list in the confirmation, with how many entries were left out of the short list. */
export interface DeleteDialogList {
  heading: string;
  items: string[];
  hidden: number;
}

export interface BranchDeleteDialogModel {
  title: string;
  /** Always shown: the deletion is permanent and the remote is left alone. */
  warning: string;
  lists: DeleteDialogList[];
  /** Shown instead of the lists when there is nothing to report, or when the check failed. */
  note: string | null;
  confirmLabel: string;
}

/** Whether a deletion must be confirmed first, from the machine-level General setting. */
export function needsConfirmation(settings: { confirmBranchDelete: boolean }): boolean {
  return settings.confirmBranchDelete;
}

/**
 * The confirmation shown before a deletion. It informs and never blocks: the confirm button stays
 * enabled whatever the preview holds. `preview` is null while it loads; `previewError` is set when
 * the check failed, in which case the user is told the check failed and can still delete.
 */
export function deleteDialogModel(
  branch: string,
  preview: BranchDeletePreview | null,
  previewError: string | null,
): BranchDeleteDialogModel {
  const base = {
    title: `Delete “${branch}”?`,
    warning:
      'This permanently deletes the local branch and its worktree. It cannot be undone. The remote branch is not touched.',
    confirmLabel: 'Delete branch',
  };
  if (previewError !== null) {
    return {
      ...base,
      lists: [],
      note: `Could not check uncommitted changes or unmerged commits: ${previewError}`,
    };
  }
  if (preview === null) {
    return { ...base, lists: [], note: 'Checking uncommitted changes and unmerged commits…' };
  }
  const lists: DeleteDialogList[] = [];
  if (preview.uncommittedCount > 0) {
    lists.push({
      heading: `Uncommitted changes in the worktree (${preview.uncommittedCount})`,
      items: preview.uncommitted,
      hidden: preview.uncommittedCount - preview.uncommitted.length,
    });
  }
  if (preview.unmergedCount > 0) {
    lists.push({
      heading: `Commits not merged into main (${preview.unmergedCount})`,
      items: preview.unmerged,
      hidden: preview.unmergedCount - preview.unmerged.length,
    });
  }
  return {
    ...base,
    lists,
    note: lists.length === 0 ? 'No uncommitted changes and no unmerged commits.' : null,
  };
}
