import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { Task } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { reviewApi } from '../api/review';
import { useReloadWorkspace } from '../app/WorkspaceDataProvider';
import { analysisHref } from '../lib/analysisUrl';
import { latestSessionForTask } from '../lib/tasks';
import { reviewHref } from '../layout/reviewScope';

/** Points the views at a task's worktree, then opens the changes or the run that produced them. */
export function useReviewTask() {
  const navigate = useNavigate();
  const reloadWorkspace = useReloadWorkspace();
  const [error, setError] = useState<string | null>(null);

  const focusWorktree = async (task: Task) => {
    if (!task.branch) return false;
    setError(null);
    try {
      await reviewApi.select(task.branch);
      await reloadWorkspace();
      return true;
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not open the review.');
      return false;
    }
  };

  /** The one Review action (ADR-0056): the link carries the task, and the page resolves its worktree. */
  const review = async (task: Task) => {
    if (!task.branch) {
      setError('This task has no worktree to review yet.');
      return;
    }
    setError(null);
    navigate(reviewHref({ kind: 'task', value: task.key }));
  };

  const analyse = async (task: Task) => {
    try {
      const sessions = await codingApi.chatSessions();
      const session = latestSessionForTask(sessions, task.key);
      if (!session) {
        setError('No agent conversation is recorded for this task yet.');
        return;
      }
      if (await focusWorktree(task)) navigate(analysisHref([session.id]));
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not open the run analysis.');
    }
  };

  return { review, analyse, error };
}
