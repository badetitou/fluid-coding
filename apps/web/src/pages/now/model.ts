// Pure logic for the shared `/api/now` state (ambient rail, first-action redirect): polling and navigation targets. No React, no I/O.
import type { NeedsYouItem, Now } from '@fluid-coding/contracts';
import { reviewHref } from '../../layout/reviewScope';
import { boardHref } from '../tasks/model';

/**
 * Where an item of `needsYou` opens. `dock` targets also open the agent dock: on a conversation
 * (`conversationId`) or on the Create a task intake (`intake`).
 */
export interface NavTarget {
  path: string;
  dock: { kind: 'conversation'; conversationId: string } | { kind: 'intake' } | null;
}

/**
 * The one target of an item, shared by the rail's Open action and the first-action redirect.
 * A question opens its conversation on the Board; a task in review opens the Board on its card.
 * A patch opens its Review scope: by branch when `toReview` knows one (a branch also matches a
 * worktree that is not linked to a task), else by task key (always present, unlike the branch;
 * the patch can be missing from `toReview` or have a null branch).
 */
export function navTarget(item: NeedsYouItem, now: Now | null = null): NavTarget {
  switch (item.kind) {
    case 'question':
      return { path: '/board', dock: { kind: 'conversation', conversationId: item.sessionId } };
    case 'patch': {
      const branch = now?.toReview.patches.items.find((patch) => patch.id === item.patchId)?.branch;
      const intent = branch ? { kind: 'branch' as const, value: branch } : { kind: 'task' as const, value: item.taskKey };
      return { path: reviewHref(intent), dock: null };
    }
    case 'taskInReview':
      return { path: boardHref(item.taskKey), dock: null };
    default:
      return { path: '/board', dock: null };
  }
}

/** Automatic refetches are throttled to one per 10 s. */
export const NOW_MIN_REFETCH_MS = 10_000;

/** The shell polls `/api/now` every 15 s while the tab is visible. */
export const NOW_POLL_MS = 15_000;

/** A hidden tab never polls: the focus and visibility handlers refresh it when it comes back. */
export function shouldPoll(visibility: DocumentVisibilityState): boolean {
  return visibility === 'visible';
}

/** Automatic refetches wait for the throttle; a user-initiated retry (`force`) runs at once. */
export function shouldRefetch(lastFetchMs: number | null, nowMs: number, force: boolean): boolean {
  if (force) return true;
  if (lastFetchMs === null) return true;
  return nowMs - lastFetchMs >= NOW_MIN_REFETCH_MS;
}
