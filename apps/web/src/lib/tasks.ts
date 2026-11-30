import {
  taskStatusLabels,
  type ChatSessionSummary,
  type Task,
  type TaskBrief,
  type TaskStatus,
} from '@fluid-coding/contracts';

/** Board columns. `archived` is a status, but it lives in its own view, never in a column. */
export type BoardStatus = Exclude<TaskStatus, 'archived'>;
export const taskStatuses: BoardStatus[] = ['todo', 'in_progress', 'in_review', 'done'];

export function groupByStatus(tasks: Task[]): Record<BoardStatus, Task[]> {
  const board: Record<BoardStatus, Task[]> = {
    todo: [],
    in_progress: [],
    in_review: [],
    done: [],
  };
  for (const task of tasks) {
    if (task.status !== 'archived') board[task.status].push(task);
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

/** First prose paragraph of an issue body, without Markdown headings or list markers. */
export function taskDescription(body: string): string {
  const lines = body.split(/\r?\n/).map((line) => line.trim());
  const start = lines.findIndex((line) => line.length > 0 && !/^#{1,6}\s/.test(line));
  if (start < 0) return '';
  const paragraph: string[] = [];
  for (const [index, line] of lines.slice(start).entries()) {
    if (!line || (index > 0 && /^[-*+]\s/.test(line))) break;
    paragraph.push(line);
  }
  return paragraph.join(' ').replace(/^[-*+]\s+(?:\[[ xX]\]\s+)?/, '').trim();
}

/** Only http(s) issue URLs become links; never trust another scheme from the wire. */
export function taskOpenUrl(remoteUrl: string | undefined): string | null {
  if (!remoteUrl) return null;
  try {
    const url = new URL(remoteUrl);
    return url.protocol === 'https:' || url.protocol === 'http:' ? url.toString() : null;
  } catch {
    return null;
  }
}

export function openCount(tasks: Task[]): number {
  return tasks.filter((task) => task.status !== 'done' && task.status !== 'archived').length;
}

/** Latest recorded conversation of a task's agent run, if any. Ties the review to its trace. */
export function latestSessionForTask(
  sessions: ChatSessionSummary[],
  taskKey: string,
): ChatSessionSummary | null {
  return (
    sessions
      .filter((session) => session.taskKey === taskKey)
      .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))[0] ?? null
  );
}

export function acceptanceProgress(brief: TaskBrief): string {
  const done = brief.acceptance.filter((item) => item.done).length;
  return `${done}/${brief.acceptance.length}`;
}

export function nextStatus(status: TaskStatus): TaskStatus {
  if (status === 'archived') return status;
  const index = taskStatuses.indexOf(status);
  return taskStatuses[Math.min(index + 1, taskStatuses.length - 1)] ?? status;
}

/** Tells the user where the server actually wrote a new issue. */
export function creationNotice(task: Task): string {
  if (task.source === 'local') return `Created ${task.key} in the local board.`;
  const forge = task.source === 'github' ? 'GitHub' : 'GitLab';
  return `Created ${task.key} on ${forge}.`;
}

/** Why the autowork toggle is unavailable for a task, or null when it can be set. Forge issues can be queued while open and in Todo. */
export function autoworkDisabledReason(task: Pick<Task, 'source' | 'status'>): string | null {
  if (task.source === 'local') return null;
  return task.status === 'todo' ? null : 'Autowork queues open Todo issues only';
}

/** The short name of a parent task on a card: `#135` for a forge issue, the key for a local one. */
export function parentLabel(parentKey: string): string {
  const hash = parentKey.lastIndexOf('#');
  return hash >= 0 ? parentKey.slice(hash) : parentKey;
}
