import { useCallback, useEffect, useState } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import type { ReviewState } from '@fluid-coding/contracts';
import { reviewApi } from '../../api/review';
import { api as tasksApi } from '../../api/tasks';
import { useReloadWorkspace, useWorkspace } from '../../app/WorkspaceDataProvider';
import {
  parseReviewIntent,
  resolveIntent,
  withoutReviewIntent,
  scopeKey,
  visibleMissing,
  type MissingRequest,
} from '../../layout/reviewScope';

/**
 * The Review page's scope: applies a `?task=`, `?branch=` or `?worktree=` link through POST /api/review
 * (ADR-0056), then keeps the active scope for the bar. The scope itself stays server state (ADR-0043).
 */
export function useReviewScope() {
  const { search, pathname } = useLocation();
  const navigate = useNavigate();
  const { generation } = useWorkspace();
  const reload = useReloadWorkspace();
  const [state, setState] = useState<ReviewState | null>(null);
  const [title, setTitle] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [missing, setMissing] = useState<MissingRequest | null>(null);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    const intent = parseReviewIntent(search);
    let live = true;
    const run = async () => {
      try {
        let next = await reviewApi.get();
        if (intent) {
          const target = resolveIntent(intent, next.options);
          if (!target) setMissing({ intent, scope: scopeKey(next) });
          else setMissing(null);
          if (target && !target.current) {
            next = await reviewApi.select(target.branch);
            await reload();
          }
        }
        if (live) {
          setState(next);
          setError(null);
        }
      } catch (reason: unknown) {
        if (live) setError(reason instanceof Error ? reason.message : 'Could not read the review scope.');
      }
      if (live && intent) navigate(`${pathname}${withoutReviewIntent(search)}`, { replace: true });
    };
    void run();
    return () => {
      live = false;
    };
    // The request is applied once per link; `generation` only refreshes the bar after a switch.
  }, [search, generation]);

  const taskKey = state?.active?.taskKey ?? null;
  useEffect(() => {
    if (!taskKey) {
      setTitle(null);
      return;
    }
    let live = true;
    tasksApi.tasks().then(
      (tasks) => live && setTitle(tasks.find((task) => task.key === taskKey)?.title ?? null),
      () => live && setTitle(null),
    );
    return () => {
      live = false;
    };
  }, [taskKey]);

  /** Returns the views to the main checkout and goes back to where the review started. */
  const back = useCallback(async () => {
    setLeaving(true);
    try {
      setMissing(null);
      setState(await reviewApi.select(null));
      await reload();
      const fromApp = (window.history.state as { idx?: number } | null)?.idx;
      if (typeof fromApp === 'number' && fromApp > 0) navigate(-1);
      else navigate('/board');
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not leave the review.');
    } finally {
      setLeaving(false);
    }
  }, [navigate, reload]);

  // The message belongs to the scope it was raised under: switching scope or leaving clears it.
  return { state, title, error, missing: visibleMissing(missing, state), leaving, back };
}
