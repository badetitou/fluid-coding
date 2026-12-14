import { useEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import { parseBoardTask, resolveBoardTask, withoutBoardTask } from '../pages/tasks/model';

interface BoardTargetOptions {
  tasks: ReadonlyArray<{ key: string }>;
  loading: boolean;
  select: (key: string) => void;
  refresh: () => Promise<void>;
}

/**
 * Selects the card a `/board?task=<key>` link names, then drops the parameter so a refresh does not
 * re-select it. It waits for a load. A key the board does not hold may have entered review since the
 * last load, so the board reloads once before giving up; an unknown key then selects nothing.
 */
export function useBoardTarget({ tasks, loading, select, refresh }: BoardTargetOptions) {
  const { pathname, search } = useLocation();
  const navigate = useNavigate();
  const reloaded = useRef<string | null>(null);
  useEffect(() => {
    const requested = parseBoardTask(search);
    if (!requested || loading) return;
    const key = resolveBoardTask(requested, tasks);
    if (!key && reloaded.current !== requested) {
      reloaded.current = requested;
      void refresh();
      return;
    }
    reloaded.current = null;
    if (key) select(key);
    navigate(`${pathname}${withoutBoardTask(search)}`, { replace: true });
  }, [search, pathname, tasks, loading, select, refresh, navigate]);
}
