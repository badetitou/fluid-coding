import { useEffect, useState } from 'react';
import type { LinkedPullRequest } from '@fluid-coding/contracts';
import { taskPullRequests } from '../api/taskPullRequests';

export type PullRequestsState =
  | { status: 'loading' }
  | { status: 'ready'; pullRequests: LinkedPullRequest[] }
  | { status: 'error'; message: string };

/** Reads the requests linked to one task. A failed read is an error state, never an empty list. */
export function useTaskPullRequests(taskKey: string): PullRequestsState {
  const [state, setState] = useState<PullRequestsState>({ status: 'loading' });
  useEffect(() => {
    let active = true;
    setState({ status: 'loading' });
    taskPullRequests(taskKey).then(
      (result) => {
        if (active) setState({ status: 'ready', pullRequests: result.pullRequests });
      },
      (reason: unknown) => {
        if (active) {
          setState({
            status: 'error',
            message: reason instanceof Error ? reason.message : 'the forge could not be read',
          });
        }
      },
    );
    return () => {
      active = false;
    };
  }, [taskKey]);
  return state;
}
