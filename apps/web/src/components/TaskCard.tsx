import type { ChecksState, Task } from '@fluid-coding/contracts';
import { parentLabel, sourceMark, statusLabel, taskDescription, taskOpenUrl } from '../lib/tasks';
import { TaskChecksIcon } from './TaskChecksIcon';

/** What a card's buttons do. Each one runs the same action as dropping the card on that column. */
export interface TaskCardActions {
  onAdvance: (task: Task) => void;
  onDelete: (key: string) => void;
  onArchive: (key: string) => void;
  onReview: (task: Task) => void;
  onMerge: (key: string) => void;
}

interface TaskCardProps {
  task: Task;
  selected: boolean;
  onSelect: (key: string) => void;
  actions: TaskCardActions;
  /** Aggregated CI state read once for the whole board; undefined means no linked request. */
  checkState?: ChecksState;
}

export function TaskCard({ task, selected, onSelect, actions, checkState }: TaskCardProps) {
  const canMerge = task.source === 'local' && task.status === 'in_review' && Boolean(task.branch);
  const description = taskDescription(task.body);
  const openUrl = taskOpenUrl(task.remoteUrl);
  const openLabel = `Open issue on ${task.source}`;
  const done = task.status === 'done';
  return (
    <li
      className={`task-card${selected ? ' is-selected' : ''}`}
      data-source={task.source}
      draggable
      onDragStart={(event) => {
        event.dataTransfer.effectAllowed = 'move';
        event.dataTransfer.setData('text/plain', task.key);
      }}
    >
      <div className="task-card-top">
        <span className="task-card-id">
          <span className="task-source-mark" title={task.source}>
            {sourceMark(task.source)}
          </span>
          #{task.number ?? '?'}
          {task.parent ? <span className="task-sub" title={`Sub-issue of ${task.parent}`}>sub of {parentLabel(task.parent)}</span> : null}
          {task.autowork && task.status === 'todo' ? <span className="task-sub" title="Autowork queued">auto</span> : null}
        </span>
        {task.source === 'github' ? <TaskChecksIcon state={checkState} /> : null}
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
        {done ? (
          <>
            <button type="button" className="task-archive" onClick={() => actions.onArchive(task.key)}>
              Archive
            </button>
            <button type="button" className="task-delete" onClick={() => actions.onDelete(task.key)}>
              Trash
            </button>
          </>
        ) : (
          <button type="button" className="task-delete" onClick={() => actions.onDelete(task.key)}>
            Supprimer
          </button>
        )}
        {task.status === 'in_review' && task.branch ? (
          <button
            type="button"
            className="task-advance"
            onClick={() => actions.onReview(task)}
            title="Inspect this task's worktree in Structure, Changes and session analysis"
          >
            Review
          </button>
        ) : null}
        {canMerge ? (
          <button
            type="button"
            className="task-merge"
            onClick={() => actions.onMerge(task.key)}
            aria-label="Merge and close"
            title={`Merge ${task.branch} into the main checkout and close ${task.key}`}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
              <circle cx="6" cy="6" r="2.5" />
              <circle cx="6" cy="18" r="2.5" />
              <circle cx="18" cy="18" r="2.5" />
              <path d="M6 8.5v7" />
              <path d="M18 15.5V11a3 3 0 0 0-3-3H10" />
              <path d="m16 4.5 2 2 3.5-3.5" />
            </svg>
          </button>
        ) : null}
        {task.source === 'local' && !done ? (
          <button
            type="button"
            className="task-advance"
            onClick={() => actions.onAdvance(task)}
            title={`Move from ${statusLabel(task.status)} and run its action`}
          >
            →
          </button>
        ) : null}
      </div>
    </li>
  );
}
