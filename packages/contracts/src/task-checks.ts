import { z } from 'zod';
import { checksStateSchema } from './task-pull-requests';

// Wire shape owned by `fluid-core` (`tasks/pull_requests.rs`); validated at the web boundary.

/**
 * `GET /api/tasks/checks?keys=...`: the CI state of every requested GitHub task, in one answer.
 * A key is absent when no pull request is linked; that is not the same as a request with no checks.
 */
export const taskChecksSchema = z.object({
  checks: z.record(z.string(), checksStateSchema).default({}),
});
export type TaskChecks = z.infer<typeof taskChecksSchema>;
export type TaskChecksByKey = TaskChecks['checks'];
