import type { TaskChecksByKey } from '@fluid-coding/contracts';

/** Board fixtures: the four aggregated states, plus a GitHub task without a linked request. */
export const taskCheckFixtures: TaskChecksByKey = {
  'github:o/r#1': 'success',
  'github:o/r#2': 'failure',
  'github:o/r#3': 'pending',
  'github:o/r#4': 'none',
  // github:o/r#5 is deliberately absent: no linked pull request.
};
