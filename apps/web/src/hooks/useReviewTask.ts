import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { Task } from '@fluid-coding/contracts';
import { reviewApi } from '../api/review';
import { useReloadWorkspace } from '../app/WorkspaceDataProvider';

/** Points the views at a task's branch and opens the changes, so the work can be reviewed. */
export function useReviewTask() {
  const navigate = useNavigate();
  const reloadWorkspace = useReloadWorkspace();
  const [error, setError] = useState<string | null>(null);

  const review = async (task: Task) => {
    if (!task.branch) return;
    setError(null);
    try {
      await reviewApi.select(task.branch);
      await reloadWorkspace();
      navigate('/changes');
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not open the review.');
    }
  };

  return { review, error };
}
