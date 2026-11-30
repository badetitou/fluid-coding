import type { Task } from '@fluid-coding/contracts';
import { statusLabel } from '../lib/tasks';
import { Icon } from './Icon';

/** What a card's buttons do. Each one runs the same action as dropping the card on that column. */
export interface TaskCardActions {
  onAdvance: (task: Task) => void;
  onDelete: (key: string) => void;
  onArchive: (key: string) => void;
  onReview: (task: Task) => void;
  onMerge: (key: string) => void;
}

interface TaskCardButtonsProps {
  task: Task;
  actions: TaskCardActions;
}

export function TaskCardButtons({ task, actions }: TaskCardButtonsProps) {
  const canMerge = task.source === 'local' && task.status === 'in_review' && Boolean(task.branch);
  const done = task.status === 'done';
  const advanceLabel = `Move from ${statusLabel(task.status)} and run its action`;
  return (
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
          Delete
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
          aria-label={advanceLabel}
          title={advanceLabel}
        >
          <Icon name="arrow-right" size={14} />
        </button>
      ) : null}
    </div>
  );
}
