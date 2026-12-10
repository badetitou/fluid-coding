import { useCallback, useEffect, useState } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import type { ReviewState, Task } from '@fluid-coding/contracts';
import { reviewApi } from '../../api/review';
import { api as tasksApi } from '../../api/tasks';
import { useReloadWorkspace, useWorkspace } from '../../app/WorkspaceDataProvider';
import {
  parseReviewIntent,
  resolveIntent,
  reviewTabPath,
  withoutReviewIntent,
} from '../../layout/reviewScope';

/**
 * The Review page's scope: applies a `?task=`, `?branch=` or `?worktree=` link through POST /api/review
 * (ADR-0056), then keeps the active scope. The scope itself stays server state (ADR-0043).
 */
export function useReviewScope() {
  const { search, pathname } = useLocation();
  const navigate = useNavigate();
  const { generation } = useWorkspace();
  const reload = useReloadWorkspace();
  const [state, setState] = useState<ReviewState | null>(null);
  const [task, setTask] = useState<Task | null>(null);
  const [taskTick, setTaskTick] = useState(0);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    const intent = parseReviewIntent(search);
    let live = true;
    const run = async () => {
      try {
        let next = await reviewApi.get();
        if (intent) {
          const target = resolveIntent(intent, next.options);
          if (!target) {
            // There is no scope bar to explain it: keep the current scope and leave a trace.
            console.warn(`No review target matches ${intent.kind} ${intent.value}.`);
          } else if (!target.current) {
            next = await reviewApi.select(target.branch);
            await reload();
          }
        }
        if (live) setState(next);
      } catch (reason: unknown) {
        console.warn('Could not read the review scope.', reason);
      }
      if (live && intent) navigate(`${reviewTabPath(pathname)}${withoutReviewIntent(search)}`, { replace: true });
    };
    void run();
    return () => {
      live = false;
    };
    // The request is applied once per link; `generation` only refreshes the scope after a switch.
  }, [search, generation]);

  const taskKey = state?.active?.taskKey ?? null;
  useEffect(() => {
    if (!taskKey) {
      setTask(null);
      return;
    }
    let live = true;
    tasksApi.tasks().then(
      (tasks) => live && setTask(tasks.find((item) => item.key === taskKey) ?? null),
      () => live && setTask(null),
    );
    return () => {
      live = false;
    };
  }, [taskKey, taskTick]);
  const refreshTask = useCallback(() => setTaskTick((tick) => tick + 1), []);

  /** Returns the views to the main checkout and goes back to where the review started. */
  const back = useCallback(async () => {
    setLeaving(true);
    try {
      setState(await reviewApi.select(null));
      await reload();
      const fromApp = (window.history.state as { idx?: number } | null)?.idx;
      if (typeof fromApp === 'number' && fromApp > 0) navigate(-1);
      else navigate('/board');
    } catch (reason: unknown) {
      console.warn('Could not leave the review.', reason);
    } finally {
      setLeaving(false);
    }
  }, [navigate, reload]);

  return { state, task, leaving, back, refreshTask };
}
