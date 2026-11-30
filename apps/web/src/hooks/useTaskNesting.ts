import { useCallback, useEffect, useMemo, useState } from 'react';
import type { Task } from '@fluid-coding/contracts';
import { subtasksState, trailAfterBack, trailAfterOpen, type Trail } from '../lib/taskNesting';
import type { TaskNesting } from '../components/TaskNestingPanel';
import type { TaskRefreshState } from '../pages/tasks/model';

interface TaskNestingOptions {
  tasks: Task[];
  selected: Task | null;
  setSelectedKey: (key: string | null) => void;
  refreshState: TaskRefreshState;
  refresh: () => Promise<void>;
}

/** Panel navigation between a parent and its sub-tasks, with Back (Alt+Left). Data comes from the server. */
export function useTaskNesting({ tasks, selected, setSelectedKey, refreshState, refresh }: TaskNestingOptions) {
  const [trail, setTrail] = useState<Trail>([]);
  const selectedKey = selected?.key ?? null;

  /** A card click starts a fresh history. */
  const select = useCallback(
    (key: string) => {
      setTrail([]);
      setSelectedKey(key);
    },
    [setSelectedKey],
  );
  const open = useCallback(
    (key: string) => {
      setTrail((current) => trailAfterOpen(current, selectedKey));
      setSelectedKey(key);
    },
    [selectedKey, setSelectedKey],
  );
  const back = useCallback(() => {
    const result = trailAfterBack(trail);
    if (!result.key) return;
    setTrail(result.trail);
    setSelectedKey(result.key);
  }, [setSelectedKey, trail]);

  useEffect(() => {
    if (trail.length === 0) return undefined;
    const onKeyDown = (event: KeyboardEvent) => {
      const editing = event.target instanceof HTMLElement && event.target.closest('input, textarea, [contenteditable="true"]');
      if (event.altKey && event.key === 'ArrowLeft' && !editing) {
        event.preventDefault();
        back();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [back, trail.length]);

  const nesting = useMemo((): TaskNesting | null => {
    if (!selected) return null;
    const parent = tasks.find((task) => task.key === selected.parent) ?? null;
    return {
      parent,
      state: subtasksState(selected, parent !== null, refreshState),
      canBack: trail.length > 0,
      onOpen: open,
      onBack: back,
      onRetry: () => void refresh(),
    };
  }, [back, open, refresh, refreshState, selected, tasks, trail.length]);

  return { nesting, select };
}
