/** The polling cadence shared by the live views: 1 s while the data changes, 3 s once it is idle. */

const POLL_INTERVAL_MS = 1000;
/** Nothing says "running", so polling slows down after this many unchanged polls. */
export const MAX_IDLE_POLLS = 10;
const IDLE_POLL_INTERVAL_MS = 3000;
export const ERROR_RETRY_MS = 3000;

/** Idle count after a poll: one more when nothing changed, else back to zero. */
export function nextIdleWhen(idle: number, unchanged: boolean): number {
  return unchanged ? idle + 1 : 0;
}

/** 1 s while the data changes, 3 s once it has been unchanged for MAX_IDLE_POLLS polls. */
export function pollDelay(idle: number): number {
  return idle >= MAX_IDLE_POLLS ? IDLE_POLL_INTERVAL_MS : POLL_INTERVAL_MS;
}
