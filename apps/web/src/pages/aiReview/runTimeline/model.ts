import type { CatDataset } from '@fluid-coding/contracts';

/** Pure helpers of the live timeline: the change check (the cadence lives in lib/livePolling). */

/** The server stamps `built` from its clock on every answer; it says nothing about the run. */
function withoutBuilt(dataset: CatDataset): Omit<CatDataset, 'built'> {
  const { built: _built, ...rest } = dataset;
  return rest;
}

/** The run's content as a string, whatever `built` says. Computed once per poll and kept for the next. */
export function datasetKey(dataset: CatDataset): string {
  return JSON.stringify(withoutBuilt(dataset));
}

/** Same run content, whatever `built` says. */
export function sameDataset(a: CatDataset, b: CatDataset): boolean {
  return datasetKey(a) === datasetKey(b);
}
