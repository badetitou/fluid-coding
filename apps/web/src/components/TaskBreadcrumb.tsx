import { ArrowLeft, ChevronRight } from 'lucide-react';
import type { Task } from '@fluid-coding/contracts';
import { parentIsOnBoard } from '../lib/taskNesting';
import { parentLabel } from '../lib/tasks';
import { Button } from './ui/button';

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
    <nav className="flex min-w-0 items-center gap-1.5 px-3.5 pt-2 text-sm text-muted-foreground" aria-label="Breadcrumb">
      {canBack ? (
        <Button variant="ghost" size="xs" onClick={onBack} title="Back (Alt+Left)" aria-keyshortcuts="Alt+ArrowLeft">
          <ArrowLeft /> Back
        </Button>
      ) : null}
      {parent ? (
        <>
          {parentIsOnBoard(task) ? (
            <Button variant="link" size="xs" className="min-w-0 max-w-3/5 justify-start px-1 text-muted-foreground hover:text-primary" title={name} onClick={() => onOpen(parent)}>
              <span className="truncate">{name}</span>
            </Button>
          ) : (
            <span className="max-w-3/5 min-w-0 truncate" title={name}>{name}</span>
          )}
          <ChevronRight className="size-3 shrink-0" aria-hidden="true" />
          <span aria-current="page">#{task.number ?? '?'}</span>
        </>
      ) : null}
    </nav>
  );
}
