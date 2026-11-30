import type { Task } from '@fluid-coding/contracts';
import { parentChipLabel, parentIsOnBoard } from '../lib/taskNesting';

interface TaskParentChipProps {
  task: Task;
  onOpenParent: (key: string) => void;
}

/** `↳ #12 Export orders` above a sub-task's title; plain text when its parent is off the board. */
export function TaskParentChip({ task, onOpenParent }: TaskParentChipProps) {
  const label = parentChipLabel(task);
  const { parent } = task;
  if (!label || !parent) return null;
  const title = task.parentTitle ? `Sub-task of ${parent}: ${task.parentTitle}` : `Sub-task of ${parent}`;
  if (!parentIsOnBoard(task)) {
    return <span className="task-parent-chip" data-plain="true" title={title}>{label}</span>;
  }
  return (
    <button type="button" className="task-parent-chip" title={title} onClick={() => onOpenParent(parent)}>
      {label}
    </button>
  );
}
