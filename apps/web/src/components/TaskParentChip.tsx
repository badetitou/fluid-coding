import type { Task } from '@fluid-coding/contracts';
import { parentChipLabel, parentIsOnBoard } from '../lib/taskNesting';

interface TaskParentChipProps {
  task: Task;
  onOpenParent: (key: string) => void;
}

const chip = '-order-1 inline-flex min-w-0 max-w-full items-center gap-1 text-sm text-muted-foreground';

/** `#12 Export orders` above a sub-task's title; plain text when its parent is off the board. */
export function TaskParentChip({ task, onOpenParent }: TaskParentChipProps) {
  const label = parentChipLabel(task);
  const { parent } = task;
  if (!label || !parent) return null;
  const title = task.parentTitle ? `Sub-task of ${parent}: ${task.parentTitle}` : `Sub-task of ${parent}`;
  if (!parentIsOnBoard(task)) {
    return <span className={chip} data-plain="true" title={title}><span className="truncate">{label}</span></span>;
  }
  return (
    <button
      type="button"
      className={`${chip} cursor-pointer rounded-sm text-left outline-none hover:text-primary focus-visible:ring-2 focus-visible:ring-ring`}
      title={title}
      onClick={() => onOpenParent(parent)}
    >
      <span className="truncate">{label}</span>
    </button>
  );
}
