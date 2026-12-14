import type { Now } from '@fluid-coding/contracts';

/**
 * Where the app opens. `dock` targets also open the agent dock: on a conversation (`conversationId`)
 * or on the Create a task intake (`intake`).
 */
export interface FirstAction {
  path: string;
  dock: { kind: 'conversation'; conversationId: string } | { kind: 'intake' } | null;
}

export const BOARD_FALLBACK: FirstAction = { path: '/board', dock: null };

/**
 * The first thing to do, from the server-ordered `needsYou` list (the client never sorts):
 * a question opens its conversation, a patch its branch in Review, a task in review the Board.
 * An empty list opens the next-task intake; no data at all falls back to the Board.
 */
export function firstAction(now: Now | null): FirstAction {
  if (!now) return BOARD_FALLBACK;
  const item = now.needsYou.items[0];
  if (!item) return { path: '/board', dock: { kind: 'intake' } };
  switch (item.kind) {
    case 'question':
      return { path: '/board', dock: { kind: 'conversation', conversationId: item.sessionId } };
    case 'patch': {
      const branch = now.toReview.patches.items.find((patch) => patch.id === item.patchId)?.branch;
      const search = branch ? `?branch=${encodeURIComponent(branch)}` : '';
      return { path: `/review/changes${search}`, dock: null };
    }
    case 'taskInReview':
      return { path: '/board', dock: null };
    default:
      return BOARD_FALLBACK;
  }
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
