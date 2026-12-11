import type { Orchestration, Task } from '@fluid-coding/contracts';
import { columnLabels, type AgentColumn } from '../lib/boardColumns';
import { ArrowRight } from 'lucide-react';
import { Button } from './ui/button';

/** What a card's buttons do. Each one runs the same action as dropping the card on that column. */
export interface TaskCardActions {
  onAdvance: (task: Task) => void;
  onDelete: (key: string) => void;
  onArchive: (key: string) => void;
  onReview: (task: Task) => void;
  /** Saves a parent's orchestration setting; rejects when the save fails. */
  onOrchestration?: (key: string, value: Orchestration) => Promise<void>;
}

interface TaskCardButtonsProps {
  task: Task;
  actions: TaskCardActions;
  /** The board column the card sits in: the advance label names it. */
  column: AgentColumn;
}

const quiet = 'text-muted-foreground';

export function TaskCardButtons({ task, actions, column }: TaskCardButtonsProps) {
  const done = task.status === 'done';
  const advanceLabel = `Move on from ${columnLabels[column]} and run its action`;
  return (
    <div className="flex flex-wrap items-center justify-end gap-1.5">
      {done ? (
        <>
          <Button variant="outline" size="xs" className={`${quiet} hover:border-success hover:text-success`} onClick={() => actions.onArchive(task.key)}>
            Archive
          </Button>
          <Button variant="outline" size="xs" className={`${quiet} hover:border-destructive hover:text-destructive`} onClick={() => actions.onDelete(task.key)}>
            Trash
          </Button>
        </>
      ) : (
        <Button variant="outline" size="xs" className={`${quiet} hover:border-destructive hover:text-destructive`} onClick={() => actions.onDelete(task.key)}>
          Delete
        </Button>
      )}
      {task.status === 'in_review' && task.branch ? (
        <Button variant="secondary" size="xs" onClick={() => actions.onReview(task)} title="Open Review scoped to this task's worktree">
          Review
        </Button>
      ) : null}
      {task.source === 'local' && !done ? (
        <Button variant="secondary" size="icon-xs" onClick={() => actions.onAdvance(task)} aria-label={advanceLabel} title={advanceLabel}>
          <ArrowRight />
        </Button>
      ) : null}
    </div>
  );
}
