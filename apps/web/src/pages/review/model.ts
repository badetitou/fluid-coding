import type { ExistingPullRequest, Task } from '@fluid-coding/contracts';
import type { DeleteConfirmation } from '../../lib/taskDelete';
import { takesReviewComment } from '../../lib/taskComment';

export type DecisionAction = 'comment' | 'merge' | 'pull-request' | 'discard';

/** The forge with a connected account for the project, as the server reports it. */
export type ForgeProvider = 'github' | 'gitlab';

/**
 * What the server says about the forge for this task: still being asked, impossible to read (the bar
 * then offers nothing it cannot be sure of), or answered with the connected provider and the request
 * that already exists for the branch.
 */
export type ForgeLookup =
  | { status: 'loading' }
  | { status: 'unavailable' }
  | { status: 'ready'; provider: ForgeProvider | null; existing: ExistingPullRequest | null };

const stateLabels: Record<ExistingPullRequest['state'], string> = { open: 'open', draft: 'draft', merged: 'merged', closed: 'closed' };

/** The word the bar shows for where an existing request stands. */
export function existingStateLabel(state: ExistingPullRequest['state']): string {
  return stateLabels[state];
}

/** A lookup that is answered and finds no forge: the bar merges locally. */
export const noForge: ForgeLookup = { status: 'ready', provider: null, existing: null };

/**
 * What the bar offers for a task: merge locally, open a pull request on the connected forge, show
 * the request that exists (its link and state), or nothing while the forge status is unreadable.
 */
export type Integration =
  | { kind: 'merge' }
  | { kind: 'open'; provider: ForgeProvider }
  | { kind: 'existing'; request: ExistingPullRequest }
  | { kind: 'unavailable' }
  | { kind: 'checking' }
  | { kind: 'pull-request'; url: string | null };

export interface DecisionPlan {
  integration: Integration;
  canComment: boolean;
  /** Why a merge or a pull request is refused before asking the server; null when it may be tried. */
  blocked: string | null;
  /** The scoped diff is still loading: merge waits instead of judging an empty list. */
  pending: boolean;
}

type PlanTask = Pick<Task, 'source' | 'status' | 'branch'> & { links: Pick<Task['links'], 'pullRequests'> };

/** The decision bar's choices for the task under review; `changedFiles` is the scoped diff size. */
export function decisionPlan(task: PlanTask, changedFiles: number | null, lookup: ForgeLookup = noForge): DecisionPlan {
  const canComment = takesReviewComment(task);
  if (lookup.status === 'loading') {
    return { integration: { kind: 'checking' }, canComment, blocked: null, pending: true };
  }
  if (lookup.status === 'unavailable') {
    return { integration: { kind: 'unavailable' }, canComment, blocked: null, pending: false };
  }
  if (lookup.existing) {
    return { integration: { kind: 'existing', request: lookup.existing }, canComment, blocked: null, pending: false };
  }
  const forge = lookup.provider;
  const linked = task.links.pullRequests[0] ?? null;
  if (linked || (task.source !== 'local' && !forge)) {
    return { integration: { kind: 'pull-request', url: linked }, canComment, blocked: null, pending: false };
  }
  const integration: Integration = forge ? { kind: 'open', provider: forge } : { kind: 'merge' };
  const verb = forge ? 'open a pull request for' : 'merge';
  if (task.status !== 'in_review') {
    const done = forge ? 'send it to the forge' : 'be merged';
    return { integration, canComment, pending: false, blocked: `Only a task in review can ${done}. It is not in review now.` };
  }
  if (!task.branch) {
    return { integration, canComment, pending: false, blocked: `This task has no branch to ${forge ? 'push' : 'merge'}.` };
  }
  if (changedFiles === null) return { integration, canComment, blocked: null, pending: true };
  if (changedFiles === 0) {
    return { integration, canComment, pending: false, blocked: `Nothing to ${forge ? 'open a pull request for' : 'merge'}: no file changed` };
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
  if (action === 'pull-request') {
    if (lower.includes('only tasks in review')) return 'Only a task in review can open a pull request. It is not in review now.';
    if (lower.includes('no forge account')) return 'No GitHub or GitLab account is connected to this project. Connect one in Settings.';
    if (lower.startsWith('could not push')) return `The branch could not be pushed. ${reason.replace(/^could not push [^:]*: /i, '')}`;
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

/** Browser-local key for the decision bar's collapsed state. */
export const decisionBarStorageKey = 'fluid:review-decision-bar-collapsed';

/** A stored value of "1" means collapsed; anything else (missing, corrupt) means expanded. */
export function parseCollapsed(raw: string | null): boolean {
  return raw === '1';
}

export function serializeCollapsed(collapsed: boolean): string {
  return collapsed ? '1' : '0';
}

/** Messages and the comment box must stay visible: a collapsed bar never hides them. */
export function barNeedsAttention(state: { writing: boolean; refusal: string | null; notice: string | null; dirtyFiles: readonly string[] | null }): boolean {
  return state.writing || state.refusal !== null || state.notice !== null || state.dirtyFiles !== null;
}

/** The bar shows its content when expanded or when something needs the user's eyes. */
export function barOpen(collapsed: boolean, attention: boolean): boolean {
  return !collapsed || attention;
}
