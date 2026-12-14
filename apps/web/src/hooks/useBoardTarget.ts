import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import { parseBoardTask, resolveBoardTask, withoutBoardTask } from '../pages/tasks/model';

/**
 * Selects the card a `/board?task=<key>` link names, then drops the parameter so a refresh does not
 * re-select it. It waits for the first load; an unknown key selects nothing and is dropped too.
 */
export function useBoardTarget(tasks: ReadonlyArray<{ key: string }>, loading: boolean, select: (key: string) => void) {
  const { pathname, search } = useLocation();
  const navigate = useNavigate();
  useEffect(() => {
    const requested = parseBoardTask(search);
    if (!requested || loading) return;
    const key = resolveBoardTask(requested, tasks);
    if (key) select(key);
    navigate(`${pathname}${withoutBoardTask(search)}`, { replace: true });
  }, [search, pathname, tasks, loading, select, navigate]);
}
