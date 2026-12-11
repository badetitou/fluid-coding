import type { TaskContext, TaskDropColumn, TaskDropResponse } from '@fluid-coding/contracts';
import { openChildrenNotice } from './taskNesting';
import type { BoardStatus } from './tasks';

/** The handoff context a board action sends with a start, as the board has always sent it. */
export const boardTaskContext: TaskContext = {
  filesToRead: ['AGENTS.md'],
  commands: ['cargo test --workspace'],
  rules: ['one issue, one branch'],
};

/**
 * The column a card dropped on this status runs an action for (#98). `todo` runs nothing: it is not
 * a drop target, so a card cannot be sent back to it.
 */
export function dropColumnFor(status: BoardStatus): TaskDropColumn | null {
  switch (status) {
    case 'in_progress':
      return 'doing';
    case 'in_review':
      return 'review';
    case 'done':
      return 'done';
    case 'todo':
      return null;
  }
}

/** What the user sees after a drop that did something. A drop that changed nothing says nothing. */
export function dropNotice(response: TaskDropResponse): string | null {
  const base = baseNotice(response);
  const open = openChildrenNotice(response.openChildren);
  return open ? [base, `${open}.`].filter(Boolean).join(' ') : base;
}

function baseNotice(response: TaskDropResponse): string | null {
  switch (response.action) {
    case 'start':
      return `Agent run started on ${response.started?.branch ?? response.task.key} in an isolated worktree.`;
    case 'orchestrate':
      return response.orchestration?.child
        ? `Started sub-task ${response.orchestration.child} of ${response.task.key} on its own branch.`
        : (response.orchestration?.message ?? `Nothing to start for ${response.task.key}.`);
    case 'review':
      return `Opened ${response.reviewBranch ?? response.task.key} in Changes.`;
    case 'merge':
      return `Merged the work of ${response.task.key} and closed it.`;
    case 'none':
      return null;
  }
}
