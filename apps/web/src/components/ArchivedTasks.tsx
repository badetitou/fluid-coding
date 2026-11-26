import type { Task } from '@fluid-coding/contracts';
import { sourceMark } from '../lib/tasks';

interface ArchivedTasksProps {
  tasks: Task[];
  onRestore: (key: string) => void;
}

export function ArchivedTasks({ tasks, onRestore }: ArchivedTasksProps) {
  if (tasks.length === 0) return <p className="muted">No archived tasks.</p>;
  return (
    <ul className="archived-list">
      {tasks.map((task) => (
        <li key={task.key} className="archived-item">
          <span className="task-card-id">
            <span className="task-source-mark">{sourceMark(task.source)}</span>#{task.number ?? '?'}
          </span>
          <span className="archived-title">{task.title}</span>
          <button type="button" className="btn btn-small" onClick={() => onRestore(task.key)}>
            Restore
          </button>
        </li>
      ))}
    </ul>
  );
}
