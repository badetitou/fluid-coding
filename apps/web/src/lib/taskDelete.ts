import type { Task } from '@fluid-coding/contracts';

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

/** Cancelling never asks for an archive: only an explicit confirmation names a task to delete. */
export function resolveDelete(pending: Task | null, decision: 'confirm' | 'cancel'): string | null {
  return pending && decision === 'confirm' ? pending.key : null;
}
