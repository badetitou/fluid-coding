import type { Task } from '@fluid-coding/contracts';
import { panelChildLimit, parentIsOnBoard, progressLabel, type SubtasksState } from '../lib/taskNesting';
import { statusLabel } from '../lib/tasks';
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
      <section className="task-subtasks-panel" aria-busy="true" aria-label="Sub-tasks">
        <h3 className="task-detail-subtitle">Sub-tasks</h3>
        {[0, 1, 2].map((row) => (
          <div key={row} className="task-skeleton-row" />
        ))}
      </section>
    );
  }
  if (state === 'error') {
    return (
      <section className="task-subtasks-panel" aria-label="Sub-tasks">
        <h3 className="task-detail-subtitle">Sub-tasks</h3>
        <p className="task-subtasks-error" role="alert">
          Sub-tasks unavailable
          <button type="button" className="btn btn-small" onClick={nesting.onRetry}>
            Retry
          </button>
        </p>
      </section>
    );
  }
  const source = task.childCounts ? task : parent;
  const counts = source?.childCounts;
  return (
    <section className="task-subtasks-panel" aria-label="Sub-tasks">
      {parent && !task.childCounts ? (
        <button type="button" className="task-parent-row" onClick={() => nesting.onOpen(parent.key)}>
          <span className="task-parent-row-label">Parent</span>
          <span className="task-child-title" title={parent.title}>{parent.title}</span>
          <span className="task-child-status">{parent.childCounts ? progressLabel(parent.childCounts) : statusLabel(parent.status)}</span>
        </button>
      ) : null}
      {counts && source ? (
        <>
          <h3 className="task-detail-subtitle">
            {task.childCounts ? 'Sub-tasks' : 'Siblings'} <span className="task-subtasks-count">{counts.done}/{counts.total}</span>
          </h3>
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
        <p className="muted">Parent {task.parent} is not on this board.</p>
      ) : null}
    </section>
  );
}
