import { taskChecksSchema, type TaskChecksByKey } from '@fluid-coding/contracts';
import { apiMode, getJson } from './client';

/** One grouped read of the board's visible GitHub cards. Mock mode has no forge. */
export function taskChecks(keys: string[]): Promise<TaskChecksByKey> {
  if (keys.length === 0 || apiMode === 'mock') return Promise.resolve({});
  const query = new URLSearchParams();
  query.set('keys', keys.join(','));
  return getJson<unknown>(`/tasks/checks?${query.toString()}`).then(
    (value) => taskChecksSchema.parse(value).checks,
  );
}
