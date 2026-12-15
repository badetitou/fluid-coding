import type { CatDataset } from '@fluid-coding/contracts';

/** Pure helpers of the live timeline: the polling cadence and the change check. */

/** The dataset changes (or has just loaded): look again soon. */
export const CHANGING_POLL_MS = 1000;
/** Unchanged for MAX_IDLE_POLLS polls: slow down. */
export const IDLE_POLL_MS = 3000;
export const ERROR_POLL_MS = 3000;
export const MAX_IDLE_POLLS = 10;

/** 1 s while the dataset changes, 3 s once it has been unchanged for MAX_IDLE_POLLS polls. */
export function pollDelay(idle: number): number {
  return idle >= MAX_IDLE_POLLS ? IDLE_POLL_MS : CHANGING_POLL_MS;
}

/** The server stamps `built` from its clock on every answer; it says nothing about the run. */
function withoutBuilt(dataset: CatDataset): Omit<CatDataset, 'built'> {
  const { built: _built, ...rest } = dataset;
  return rest;
}

/** Same run content, whatever `built` says. */
export function sameDataset(a: CatDataset, b: CatDataset): boolean {
  return JSON.stringify(withoutBuilt(a)) === JSON.stringify(withoutBuilt(b));
}

/** Idle count after a poll: one more when nothing changed, else back to zero. */
export function nextIdle(idle: number, prev: CatDataset | null, next: CatDataset): number {
  return prev && sameDataset(prev, next) ? idle + 1 : 0;
}
