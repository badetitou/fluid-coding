import type { Now } from '@fluid-coding/contracts';
import { navTarget, type NavTarget } from './model';

/** Where the app opens: the same target as the rail's Open action. */
export type FirstAction = NavTarget;

export const BOARD_FALLBACK: FirstAction = { path: '/board', dock: null };

/**
 * The first thing to do, from the server-ordered `needsYou` list (the client never sorts):
 * a question opens its conversation, a patch its task in Review, a task in review its card on the Board.
 * An empty list opens the next-task intake; no data at all falls back to the Board.
 */
export function firstAction(now: Now | null): FirstAction {
  if (!now) return BOARD_FALLBACK;
  const item = now.needsYou.items[0];
  if (!item) return { path: '/board', dock: { kind: 'intake' } };
  return navTarget(item, now);
}

/** How long `/` waits for `/api/now` before giving up and opening the Board. */
export const FIRST_ACTION_TIMEOUT_MS = 4_000;

let consumed = false;

/** True until the redirect has run once in this app open (a reload resets it). */
export function firstActionPending(): boolean {
  return !consumed;
}

/** Records that the redirect ran, so later visits to `/` do not repeat it. */
export function markFirstActionDone(): void {
  consumed = true;
}

/** Test hook: forget that the redirect ran. */
export function resetFirstAction(): void {
  consumed = false;
}
