import type { Task } from '@fluid-coding/contracts';
import { statusLabel } from '../lib/tasks';
import { Icon } from './Icon';

/** What a card's buttons do. Each one runs the same action as dropping the card on that column. */
export interface TaskCardActions {
  onAdvance: (task: Task) => void;
  onDelete: (key: string) => void;
  onArchive: (key: string) => void;
  onReview: (task: Task) => void;
}

interface TaskCardButtonsProps {
  task: Task;
  actions: TaskCardActions;
}

export function TaskCardButtons({ task, actions }: TaskCardButtonsProps) {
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
          title="Open Review scoped to this task's worktree"
        >
          Review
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
