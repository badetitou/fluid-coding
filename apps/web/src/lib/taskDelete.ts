import type { ArchiveTaskResponse, Task } from '@fluid-coding/contracts';

export interface DeleteConfirmation {
  title: string;
  message: string;
  confirmLabel: string;
}

/** What the confirmation popup tells the user: local tasks are archived, forge issues are closed. */
export function deleteConfirmation(task: Task): DeleteConfirmation {
  if (task.source === 'local') {
    return {
      title: `Delete ${task.key}?`,
      message: `"${task.title}" will be archived and removed from the board. You can restore it from Archived.`,
      confirmLabel: 'Archive task',
    };
  }
  const forge = task.source === 'github' ? 'GitHub' : 'GitLab';
  return {
    title: `Delete ${task.key}?`,
    message: `"${task.title}" will be closed on ${forge}.`,
    confirmLabel: `Close on ${forge}`,
  };
}

/** The notice after a delete or close: what happened, and why a branch was kept or could not be cleaned up (#391). */
export function archiveNotice({ task, branchCleanup }: ArchiveTaskResponse): string {
  const base =
    task.source === 'local' ? `Archived ${task.key}.` : `Closed ${task.key} on ${task.source}.`;
  if (!branchCleanup) return base;
  switch (branchCleanup.kind) {
    case 'removed':
      return `${base} Removed the worktree and branch ${branchCleanup.branch}.`;
    case 'kept':
      return `${base} Kept the branch ${branchCleanup.branch}: ${branchCleanup.reasons.join('; ')}.`;
    case 'failed':
      return `${base} Could not clean up the branch ${branchCleanup.branch}: ${branchCleanup.message}`;
  }
}

/** Cancelling never asks for an archive: only an explicit confirmation names a task to delete. */
export function resolveDelete(pending: Task | null, decision: 'confirm' | 'cancel'): string | null {
  return pending && decision === 'confirm' ? pending.key : null;
}
