import type { Task, TaskChecksByKey } from '@fluid-coding/contracts';
import { groupByStatus, statusLabel, taskStatuses, type BoardStatus } from '../lib/tasks';
import { dropColumnFor } from '../lib/taskDrop';
import { useState } from 'react';
import { cn } from '@/lib/utils';
import { Badge } from './ui/badge';
import { readExpanded, writeExpanded } from '../lib/taskNesting';
import type { TaskRunsByKey } from '../lib/taskRun';
import { TaskCard, type TaskCardActions } from './TaskCard';

interface TaskBoardProps {
  tasks: Task[];
  selectedKey: string | null;
  onSelect: (key: string) => void;
  /** A card dropped on a column: the server runs that column's action (#98). */
  onDrop: (key: string, status: BoardStatus) => void;
  actions: TaskCardActions;
  /** One grouped CI read for the whole board (#122); no card fetches its own state. */
  checks?: TaskChecksByKey;
  /** One read of the chat summaries for the whole board (#207): the agent state per task. */
  runs?: TaskRunsByKey;
}

function sessionStorageOrNull(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

const columnAccent: Record<BoardStatus, string> = {
  todo: '',
  in_progress: 'border-t-2 border-t-primary',
  in_review: 'border-t-2 border-t-info',
  done: 'border-t-2 border-t-success',
};

export function TaskBoard({ tasks, selectedKey, onSelect, onDrop, actions, checks = {}, runs = {} }: TaskBoardProps) {
  const board = groupByStatus(tasks);
  const [over, setOver] = useState<BoardStatus | null>(null);
  const [expanded, setExpanded] = useState(() => readExpanded(sessionStorageOrNull()));
  const toggleExpanded = (key: string) =>
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      writeExpanded(sessionStorageOrNull(), next);
      return next;
    });
  return (
    <div className="grid min-w-0 snap-x snap-mandatory grid-cols-[repeat(4,minmax(220px,1fr))] gap-2.5 overflow-x-auto pb-2 max-[900px]:grid-cols-[repeat(4,minmax(240px,80%))]">
      {taskStatuses.map((status: BoardStatus) => {
        const droppable = dropColumnFor(status) !== null;
        return (
          <section
            key={status}
            aria-label={statusLabel(status)}
            data-status={status}
            data-droppable={droppable}
            data-over={over === status}
            className={cn(
              'flex min-h-56 min-w-0 snap-start flex-col gap-2 rounded-md border bg-[var(--column-bg)] p-2.5 transition-colors motion-reduce:transition-none data-[over=true]:border-primary data-[over=true]:bg-accent',
              columnAccent[status],
            )}
            onDragOver={
              droppable
                ? (event) => {
                    event.preventDefault();
                    event.dataTransfer.dropEffect = 'move';
                    setOver(status);
                  }
                : undefined
            }
            onDragLeave={droppable ? () => setOver(null) : undefined}
            onDrop={
              droppable
                ? (event) => {
                    event.preventDefault();
                    setOver(null);
                    const key = event.dataTransfer.getData('text/plain');
                    if (key) onDrop(key, status);
                  }
                : undefined
            }
          >
            <header className="flex items-center justify-between gap-2 border-b border-line-soft pb-1.5 text-sm font-bold capitalize">
              <h2>{statusLabel(status)}</h2>
              <Badge variant="secondary" className="min-w-5 text-muted-foreground">{board[status].length}</Badge>
            </header>
            <ul className="grid min-w-0 grid-cols-[minmax(0,1fr)] content-start gap-2">
              {board[status].map((task) => (
                <TaskCard
                  key={task.key}
                  task={task}
                  selected={task.key === selectedKey}
                  onSelect={onSelect}
                  actions={actions}
                  signals={{ checks: checks[task.key], run: runs[task.key] }}
                  expanded={expanded.has(task.key)}
                  onToggleExpand={toggleExpanded}
                />
              ))}
            </ul>
            {board[status].length === 0 ? (
              <p className="rounded-md border border-dashed py-4 text-center text-sm text-muted-foreground">
                {droppable ? 'Drop a task here' : 'Nothing here yet'}
              </p>
            ) : null}
          </section>
        );
      })}
    </div>
  );
}
