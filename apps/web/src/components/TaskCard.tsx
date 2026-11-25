import type { Task } from '@fluid-coding/contracts';
import { sourceMark, statusLabel } from '../lib/tasks';

interface TaskCardProps {
  task: Task;
  selected: boolean;
  onSelect: (key: string) => void;
  onAdvance: (key: string) => void;
}

export function TaskCard({ task, selected, onSelect, onAdvance }: TaskCardProps) {
  return (
    <li className={`task-card${selected ? ' is-selected' : ''}`} data-source={task.source}>
      <button type="button" className="task-card-main" onClick={() => onSelect(task.key)}>
        <span className="task-card-id">
          <span className="task-source-mark" title={task.source}>
            {sourceMark(task.source)}
          </span>
          #{task.number ?? '?'}
          {task.parent ? <span className="task-sub">sub</span> : null}
        </span>
        <span className="task-card-title">{task.title}</span>
        <span className="task-card-labels">
          {task.labels.map((label) => (
            <span key={label} className="chip">
              {label}
            </span>
          ))}
        </span>
      </button>
      {task.source === 'local' ? (
        <button type="button" className="task-advance" onClick={() => onAdvance(task.key)} title={`Move from ${statusLabel(task.status)}`}>
          →
        </button>
      ) : null}
    </li>
  );
}
