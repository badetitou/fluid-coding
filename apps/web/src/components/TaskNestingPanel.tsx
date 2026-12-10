import type { Task } from '@fluid-coding/contracts';
import { panelChildLimit, parentIsOnBoard, progressLabel, type SubtasksState } from '../lib/taskNesting';
import { statusLabel } from '../lib/tasks';
import { Button } from './ui/button';
import { Skeleton } from './ui/skeleton';
import { TaskSectionTitle } from './TaskSectionTitle';
import { TaskChildList } from './TaskChildList';
import { TaskProgress } from './TaskProgress';

/** What the task panel needs to show nesting; the page owns the history and the refresh. */
export interface TaskNesting {
  /** The parent task when the board has loaded it. */
  parent: Task | null;
  state: SubtasksState;
  canBack: boolean;
  onOpen: (key: string) => void;
  onBack: () => void;
  onRetry: () => void;
}

interface TaskNestingPanelProps {
  task: Task;
  nesting: TaskNesting;
}

/** The "Sub-tasks" section of the task panel: children of a parent, or the parent and siblings of a child. */
export function TaskNestingPanel({ task, nesting }: TaskNestingPanelProps) {
  const { parent, state } = nesting;
  if (state === 'hidden') return null;
  if (state === 'loading') {
    return (
      <section aria-busy="true" aria-label="Sub-tasks">
        <TaskSectionTitle>Sub-tasks</TaskSectionTitle>
        <div className="grid gap-1">
          {[0, 1, 2].map((row) => (
            <Skeleton key={row} className="h-6.5" />
          ))}
        </div>
      </section>
    );
  }
  if (state === 'error') {
    return (
      <section aria-label="Sub-tasks">
        <TaskSectionTitle>Sub-tasks</TaskSectionTitle>
        <p className="flex items-center justify-between gap-2 text-sm text-destructive" role="alert">
          Sub-tasks unavailable
          <Button variant="outline" size="sm" onClick={nesting.onRetry}>
            Retry
          </Button>
        </p>
      </section>
    );
  }
  const source = task.childCounts ? task : parent;
  const counts = source?.childCounts;
  return (
    <section aria-label="Sub-tasks">
      {parent && !task.childCounts ? (
        <Button
          variant="outline"
          className="mt-3.5 grid h-auto min-h-8 w-full grid-cols-[auto_minmax(0,1fr)_auto] gap-2 px-2 py-1.5 text-left text-sm font-normal text-muted-foreground hover:border-primary"
          onClick={() => nesting.onOpen(parent.key)}
        >
          <span className="text-info">Parent</span>
          <span className="truncate" title={parent.title}>{parent.title}</span>
          <span className="whitespace-nowrap">{parent.childCounts ? progressLabel(parent.childCounts) : statusLabel(parent.status)}</span>
        </Button>
      ) : null}
      {counts && source ? (
        <>
          <TaskSectionTitle>
            {task.childCounts ? 'Sub-tasks' : 'Siblings'} <span className="text-muted-foreground">{counts.done}/{counts.total}</span>
          </TaskSectionTitle>
          <TaskProgress counts={counts} />
          <TaskChildList
            key={task.key}
            items={source.childItems ?? []}
            total={counts.total}
            limit={panelChildLimit}
            currentKey={task.key}
            onOpen={nesting.onOpen}
            wrap
          />
        </>
      ) : parent === null && task.parent && !parentIsOnBoard(task) ? (
        <p className="mt-3.5 text-sm text-muted-foreground">Parent {task.parent} is not on this board.</p>
      ) : null}
    </section>
  );
}
