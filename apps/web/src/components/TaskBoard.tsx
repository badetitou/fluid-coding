import type { Task, TaskChecksByKey } from '@fluid-coding/contracts';
import { groupByStatus, statusLabel, taskStatuses, type BoardStatus } from '../lib/tasks';
import { dropColumnFor } from '../lib/taskDrop';
import { useState } from 'react';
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

export function TaskBoard({ tasks, selectedKey, onSelect, onDrop, actions, checks = {}, runs = {} }: TaskBoardProps) {
  const board = groupByStatus(tasks);
  const [expanded, setExpanded] = useState(() => readExpanded(sessionStorageOrNull()));
  const toggleExpanded = (key: string) =>
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      writeExpanded(sessionStorageOrNull(), next);
      return next;
    });
  return (
    <div className="task-board">
      {taskStatuses.map((status: BoardStatus) => {
        const droppable = dropColumnFor(status) !== null;
        return (
          <section
            key={status}
            className="task-column"
            data-status={status}
            data-droppable={droppable}
            onDragOver={
              droppable
                ? (event) => {
                    event.preventDefault();
                    event.dataTransfer.dropEffect = 'move';
                  }
                : undefined
            }
            onDrop={
              droppable
                ? (event) => {
                    event.preventDefault();
                    const key = event.dataTransfer.getData('text/plain');
                    if (key) onDrop(key, status);
                  }
                : undefined
            }
          >
            <header className="task-column-head">
              <h2>{statusLabel(status)}</h2>
              <span className="task-column-count">{board[status].length}</span>
            </header>
            <ul className="task-column-list">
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
          </section>
        );
      })}
    </div>
  );
}
