// Pure logic for the shared `/api/now` state (ambient rail, first-action redirect): polling and navigation targets. No React, no I/O.
import type { NeedsYouItem } from '@fluid-coding/contracts';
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
 * A question opens its conversation on the Board; a patch opens its task's Review scope (`?task=`: the
 * task key is always present, the branch can be null); a task in review opens the Board on its card.
 */
export function navTarget(item: NeedsYouItem): NavTarget {
  switch (item.kind) {
    case 'question':
      return { path: '/board', dock: { kind: 'conversation', conversationId: item.sessionId } };
    case 'patch':
      return { path: reviewHref({ kind: 'task', value: item.taskKey }), dock: null };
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
