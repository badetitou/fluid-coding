import type { Task, TaskPatch } from '@fluid-coding/contracts';
import { groupByStatus, nextStatus, statusLabel, taskStatuses, type BoardStatus } from '../lib/tasks';
import { TaskCard } from './TaskCard';

interface TaskBoardProps {
  tasks: Task[];
  selectedKey: string | null;
  onSelect: (key: string) => void;
  onMove: (key: string, patch: TaskPatch) => void;
  onDelete: (key: string) => void;
  onReview: (task: Task) => void;
  onMerge: (key: string) => void;
}

export function TaskBoard({ tasks, selectedKey, onSelect, onMove, onDelete, onReview, onMerge }: TaskBoardProps) {
  const board = groupByStatus(tasks);
  return (
    <div className="task-board">
      {taskStatuses.map((status: BoardStatus) => (
        <section key={status} className="task-column" data-status={status}>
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
                onDelete={onDelete}
                onReview={onReview}
                onMerge={onMerge}
                onAdvance={(key) => onMove(key, { status: nextStatus(task.status) })}
              />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
