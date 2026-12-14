// Pure polling logic for the shared `/api/now` state (ambient rail, first-action redirect). No React, no I/O.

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
