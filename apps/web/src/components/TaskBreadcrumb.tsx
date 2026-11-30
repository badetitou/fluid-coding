import type { Task } from '@fluid-coding/contracts';
import { parentIsOnBoard } from '../lib/taskNesting';
import { parentLabel } from '../lib/tasks';
import { Icon } from './Icon';

interface TaskBreadcrumbProps {
  task: Task;
  canBack: boolean;
  onOpen: (key: string) => void;
  onBack: () => void;
}

/** `Parent title > #n` at the top of the panel for a sub-task, with Back (Alt+Left) after navigating. */
export function TaskBreadcrumb({ task, canBack, onOpen, onBack }: TaskBreadcrumbProps) {
  if (!task.parent && !canBack) return null;
  const { parent } = task;
  const name = task.parentTitle ?? (parent ? parentLabel(parent) : '');
  return (
    <nav className="task-breadcrumb" aria-label="Breadcrumb">
      {canBack ? (
        <button type="button" className="task-breadcrumb-back" onClick={onBack} title="Back (Alt+Left)" aria-keyshortcuts="Alt+ArrowLeft">
          ← Back
        </button>
      ) : null}
      {parent ? (
        <>
          {parentIsOnBoard(task) ? (
            <button type="button" className="task-breadcrumb-parent" title={name} onClick={() => onOpen(parent)}>
              {name}
            </button>
          ) : (
            <span className="task-breadcrumb-parent" title={name}>{name}</span>
          )}
          <Icon name="chevron-right" size={12} />
          <span aria-current="page">#{task.number ?? '?'}</span>
        </>
      ) : null}
    </nav>
  );
}
