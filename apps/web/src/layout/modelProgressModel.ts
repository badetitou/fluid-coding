import type { ModelStatus } from '@fluid-coding/contracts';

type ModelState = ModelStatus['state'];

/** The Model is building or rebuilding a version: the status bar shows progress. */
export function isProcessing(state: ModelState): boolean {
  return state === 'indexing';
}

/** Poll faster while a build runs so the spinner ends promptly; slower when idle or when the request failed. */
export function nextPollDelay(state: ModelState | null): number {
  return state === 'indexing' ? 1000 : 5000;
}
