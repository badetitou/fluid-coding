import { useRef, useState } from 'react';
import type { Task, TaskChecksByKey } from '@fluid-coding/contracts';
import { agentColumns, placementSignature, placeTasks } from '../lib/boardColumns';
import type { BoardStatus } from '../lib/tasks';
import { readExpanded, writeExpanded } from '../lib/taskNesting';
import type { TaskRunsByKey } from '../lib/taskRun';
import { useCardFocus } from '../hooks/useCardFocus';
import { useFlip } from '../hooks/useFlip';
import { cn } from '@/lib/utils';
import { BoardColumn, type BoardLayout } from './BoardColumn';
import { TaskCard, type TaskCardActions } from './TaskCard';

/** What the board read once for every card (#122, #207). */
export interface TaskBoardSignals {
  checks?: TaskChecksByKey;
  runs?: TaskRunsByKey;
}

export interface TaskBoardDisplay {
  view?: BoardLayout;
  loading?: boolean;
}

interface TaskBoardProps {
  tasks: Task[];
  selectedKey: string | null;
  onSelect: (key: string) => void;
  /** A card dropped on a column: the server runs that column's action (#98). */
  onDrop: (key: string, status: BoardStatus) => void;
  actions: TaskCardActions;
  signals?: TaskBoardSignals;
  display?: TaskBoardDisplay;
}

function sessionStorageOrNull(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

/** The Agent inbox (#330): columns by what the agent needs, or the same cards as a list. */
export function TaskBoard({ tasks, selectedKey, onSelect, onDrop, actions, signals = {}, display = {} }: TaskBoardProps) {
  const { checks = {}, runs = {} } = signals;
  const { view = 'board', loading = false } = display;
  const board = placeTasks(tasks, runs);
  const root = useRef<HTMLDivElement>(null);
  const signature = placementSignature(board);
  useFlip(root, signature);
  useCardFocus(root, signature);
  // Open Activity panels live here, not in the cards: a card moving column is remounted.
  const [activityOpen, setActivityOpen] = useState<ReadonlySet<string>>(() => new Set());
  const setActivity = (key: string, open: boolean) =>
    setActivityOpen((current) => {
      const next = new Set(current);
      if (open) next.add(key);
      else next.delete(key);
      return next;
    });
  const [expanded, setExpanded] = useState(() => readExpanded(sessionStorageOrNull()));
  const toggleExpanded = (key: string) =>
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      writeExpanded(sessionStorageOrNull(), next);
      return next;
    });
  return (
    <div
      ref={root}
      data-view={view}
      className={cn(
        'min-w-0 pb-2',
        view === 'board'
          ? 'grid snap-x snap-mandatory grid-cols-[repeat(4,minmax(200px,1fr))_minmax(150px,0.6fr)] gap-2.5 overflow-x-auto max-[900px]:grid-cols-[repeat(5,minmax(220px,70%))]'
          : 'grid gap-2.5',
      )}
    >
      {agentColumns.map((column) => (
        <BoardColumn
          key={column}
          column={column}
          layout={view}
          items={board[column]}
          loading={loading && tasks.length === 0}
          onDrop={onDrop}
          renderItem={(task) => (
            <TaskCard
              key={task.key}
              task={task}
              selected={task.key === selectedKey}
              onSelect={onSelect}
              actions={actions}
              signals={{ checks: checks[task.key], run: runs[task.key] }}
              panels={{
                expanded: expanded.has(task.key),
                onToggleExpand: toggleExpanded,
                activityOpen: activityOpen.has(task.key),
                onActivityOpenChange: setActivity,
              }}
            />
          )}
        />
      ))}
    </div>
  );
}
