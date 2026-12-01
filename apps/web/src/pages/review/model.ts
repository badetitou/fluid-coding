import type { Task } from '@fluid-coding/contracts';
import type { DeleteConfirmation } from '../../lib/taskDelete';
import { takesReviewComment } from '../../lib/taskComment';

export type DecisionAction = 'comment' | 'merge' | 'discard';

/** What the bar offers for a task: merge locally, open the pull request on a forge, or neither. */
export type Integration = { kind: 'merge' } | { kind: 'pull-request'; url: string | null };

export interface DecisionPlan {
  integration: Integration;
  canComment: boolean;
  /** Why a local merge is refused before asking the server; null when it may be tried. */
  blocked: string | null;
  /** The scoped diff is still loading: merge waits instead of judging an empty list. */
  pending: boolean;
}

type PlanTask = Pick<Task, 'source' | 'status' | 'branch'> & { links: Pick<Task['links'], 'pullRequests'> };

/** The decision bar's choices for the task under review; `changedFiles` is the scoped diff size. */
export function decisionPlan(task: PlanTask, changedFiles: number | null): DecisionPlan {
  const canComment = takesReviewComment(task);
  if (task.source !== 'local') {
    const url = task.links.pullRequests[0] ?? null;
    return { integration: { kind: 'pull-request', url }, canComment, blocked: null, pending: false };
  }
  const integration: Integration = { kind: 'merge' };
  if (task.status !== 'in_review') {
    return { integration, canComment, pending: false, blocked: 'Only a task in review can be merged. It is not in review now.' };
  }
  if (!task.branch) return { integration, canComment, pending: false, blocked: 'This task has no branch to merge.' };
  if (changedFiles === null) return { integration, canComment, blocked: null, pending: true };
  if (changedFiles === 0) {
    return { integration, canComment, pending: false, blocked: 'Nothing to merge: no file changed' };
  }
  return { integration, canComment, blocked: null, pending: false };
}

/** Server errors arrive as `<path> failed: <reason>`; the reason is what the user needs. */
export function serverReason(message: string): string {
  const match = /failed: ([\s\S]*)$/.exec(message);
  return (match?.[1] ?? message).trim();
}

function mergeRefusal(lower: string, reason: string): string | null {
  if (lower.includes('merge is already in progress')) {
    return 'The main checkout is in the middle of a merge. Finish or abort it, then merge again.';
  }
  if (/your local changes to the following files would be overwritten|commit your changes or stash them|untracked working tree files would be overwritten/.test(lower)) {
    return 'The main checkout has uncommitted changes. Commit or stash them, then merge again.';
  }
  if (lower.includes('automatic merge failed') || lower.includes('conflict (')) {
    return 'The branch conflicts with main. The merge was undone; fix the conflict from the task, then merge again.';
  }
  if (lower.includes('only tasks in review')) return 'Only a task in review can be merged. It is not in review now.';
  if (lower.includes('no branch')) return 'This task has no branch to merge.';
  if (lower.includes('no open pull or merge request')) {
    return 'No open pull request exists for this branch yet. Open one on the forge first.';
  }
  if (lower.includes('could not merge')) return `The merge was refused: ${reason}`;
  return null;
}

/** Maps the server's refusal codes and git output to a sentence that names the cause and the next step. */
export function refusalMessage(action: DecisionAction, message: string): string {
  const reason = serverReason(message);
  const lower = reason.toLowerCase();
  if (action === 'merge') {
    const known = mergeRefusal(lower, reason);
    if (known) return known;
  }
  if (action === 'comment') {
    if (lower.includes('blank')) return 'Write a comment before sending it.';
    if (lower.includes('only a task in review')) return 'Only a task in review takes a comment. It is not in review now.';
    if (lower.includes('only supported on local')) {
      return 'Comments re-run the agent in a local worktree. Comment on the forge for this task.';
    }
  }
  return reason || 'The server refused the action without a reason.';
}

/** The confirmation before Discard: a local task is archived, a forge issue is closed on the forge. */
export function discardConfirmation(task: Pick<Task, 'key' | 'title' | 'source'>): DeleteConfirmation {
  if (task.source === 'local') {
    return {
      title: `Discard ${task.key}?`,
      message: `The worktree and the branch of "${task.title}" will be deleted, unmerged work included, and the task archived. This cannot be undone.`,
      confirmLabel: 'Discard branch',
    };
  }
  const forge = task.source === 'github' ? 'GitHub' : 'GitLab';
  return {
    title: `Discard ${task.key}?`,
    message: `"${task.title}" will be closed on ${forge}.`,
    confirmLabel: `Close on ${forge}`,
  };
}
