import type { Task, TaskPatch, TaskStatus } from '@fluid-coding/contracts';
import { groupByStatus, nextStatus, statusLabel, taskStatuses } from '../lib/tasks';
import { TaskCard } from './TaskCard';

interface TaskBoardProps {
  tasks: Task[];
  selectedKey: string | null;
  onSelect: (key: string) => void;
  onMove: (key: string, patch: TaskPatch) => void;
}

export function TaskBoard({ tasks, selectedKey, onSelect, onMove }: TaskBoardProps) {
  const board = groupByStatus(tasks);
  return (
    <div className="task-board">
      {taskStatuses.map((status: TaskStatus) => (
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
                onAdvance={(key) => onMove(key, { status: nextStatus(task.status) })}
              />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
