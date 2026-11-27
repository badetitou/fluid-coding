import type { Task } from '@fluid-coding/contracts';
import { sourceMark, statusLabel, taskDescription, taskOpenUrl } from '../lib/tasks';

interface TaskCardProps {
  task: Task;
  selected: boolean;
  onSelect: (key: string) => void;
  onAdvance: (key: string) => void;
  onDelete: (key: string) => void;
  onReview: (task: Task) => void;
}

export function TaskCard({ task, selected, onSelect, onAdvance, onDelete, onReview }: TaskCardProps) {
  const description = taskDescription(task.body);
  const openUrl = taskOpenUrl(task.remoteUrl);
  const openLabel = `Open issue on ${task.source}`;
  return (
    <li className={`task-card${selected ? ' is-selected' : ''}`} data-source={task.source}>
      <div className="task-card-top">
        <span className="task-card-id">
          <span className="task-source-mark" title={task.source}>
            {sourceMark(task.source)}
          </span>
          #{task.number ?? '?'}
          {task.parent ? <span className="task-sub">sub</span> : null}
        </span>
        {openUrl ? (
          <a
            className="task-card-open"
            href={openUrl}
            target="_blank"
            rel="noreferrer"
            aria-label={openLabel}
            title={openLabel}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
              <path d="M15 3h6v6" />
              <path d="M10 14 21 3" />
              <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
            </svg>
          </a>
        ) : null}
      </div>
      <button type="button" className="task-card-main" onClick={() => onSelect(task.key)}>
        <span className="task-card-title">{task.title}</span>
        {description ? <span className="task-card-desc">{description}</span> : null}
        <span className="task-card-labels">
          {task.labels.map((label) => (
            <span key={label} className="chip">
              {label}
            </span>
          ))}
        </span>
      </button>
      <div className="task-card-actions">
        <button type="button" className="task-delete" onClick={() => onDelete(task.key)}>
          Supprimer
        </button>
        {task.status === 'in_review' && task.branch ? (
          <button
            type="button"
            className="task-advance"
            onClick={() => onReview(task)}
            title="Inspect this task's worktree in Structure, Changes and session analysis"
          >
            Review
          </button>
        ) : null}
        {task.source === 'local' ? (
          <button type="button" className="task-advance" onClick={() => onAdvance(task.key)} title={`Move from ${statusLabel(task.status)}`}>
            →
          </button>
        ) : null}
      </div>
    </li>
  );
}
