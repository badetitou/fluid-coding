import {
  taskStatusLabels,
  type Task,
  type TaskBrief,
  type TaskStatus,
} from '@fluid-coding/contracts';

export const taskStatuses: TaskStatus[] = ['todo', 'in_progress', 'in_review', 'done'];

export function groupByStatus(tasks: Task[]): Record<TaskStatus, Task[]> {
  const board: Record<TaskStatus, Task[]> = {
    todo: [],
    in_progress: [],
    in_review: [],
    done: [],
  };
  for (const task of tasks) {
    board[task.status].push(task);
  }
  for (const column of Object.values(board)) {
    column.sort((a, b) => (a.number ?? 0) - (b.number ?? 0));
  }
  return board;
}

export function statusLabel(status: TaskStatus): string {
  return taskStatusLabels[status];
}

export function sourceMark(source: Task['source']): string {
  switch (source) {
    case 'local':
      return '⌂';
    case 'github':
      return '◇';
    case 'gitlab':
      return '◆';
  }
}

export function openCount(tasks: Task[]): number {
  return tasks.filter((task) => task.status !== 'done').length;
}

export function acceptanceProgress(brief: TaskBrief): string {
  const done = brief.acceptance.filter((item) => item.done).length;
  return `${done}/${brief.acceptance.length}`;
}

export function nextStatus(status: TaskStatus): TaskStatus {
  const index = taskStatuses.indexOf(status);
  return taskStatuses[Math.min(index + 1, taskStatuses.length - 1)] ?? status;
}
