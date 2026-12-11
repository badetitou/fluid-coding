import type { Task } from '@fluid-coding/contracts';
import type { TaskRun, TaskRunsByKey } from './taskRun';
import type { BoardStatus } from './tasks';

/** The Agent inbox columns: what the agent needs, not only the task status (#330). */
export type AgentColumn = 'todo' | 'needs_you' | 'running' | 'ready' | 'done';

export const agentColumns: AgentColumn[] = ['todo', 'needs_you', 'running', 'ready', 'done'];

export const columnLabels: Record<AgentColumn, string> = {
  todo: 'Todo',
  needs_you: 'Needs you',
  running: 'Running',
  ready: 'Ready for review',
  done: 'Done',
};

/** Hint shown in an empty column. */
export const columnHints: Record<AgentColumn, string> = {
  todo: 'Nothing waiting to start',
  needs_you: 'The agent does not need you',
  running: 'No agent is running',
  ready: 'Nothing to review yet',
  done: 'Nothing merged yet',
};

/**
 * Where one card lives. A waiting or failed run needs the user before anything else; then a running
 * one; then a task in review, or in progress with no live run (the run finished): ready for review.
 */
export function placeTask(task: Pick<Task, 'status'>, run?: Pick<TaskRun, 'state'>): AgentColumn {
  if (task.status === 'done' || task.status === 'archived') return 'done';
  if (run?.state === 'waiting' || run?.state === 'failed') return 'needs_you';
  if (run?.state === 'running') return 'running';
  if (task.status === 'in_review' || task.status === 'in_progress') return 'ready';
  return 'todo';
}

export function placeTasks(tasks: Task[], runs: TaskRunsByKey): Record<AgentColumn, Task[]> {
  const board: Record<AgentColumn, Task[]> = { todo: [], needs_you: [], running: [], ready: [], done: [] };
  for (const task of tasks) {
    if (task.status !== 'archived') board[placeTask(task, runs[task.key])].push(task);
  }
  for (const column of Object.values(board)) column.sort((a, b) => (a.number ?? 0) - (b.number ?? 0));
  return board;
}

/**
 * The status whose action a drop on this column runs (#98): Running starts the work, Ready opens the
 * review, Done merges. Todo and Needs you are decided by the agent, never by a drop.
 */
export function dropStatusFor(column: AgentColumn): BoardStatus | null {
  switch (column) {
    case 'running':
      return 'in_progress';
    case 'ready':
      return 'in_review';
    case 'done':
      return 'done';
    case 'todo':
    case 'needs_you':
      return null;
  }
}

/** One string that changes only when a card changes column: the trigger of the FLIP move. */
export function placementSignature(board: Record<AgentColumn, Task[]>): string {
  return agentColumns.map((column) => `${column}:${board[column].map((task) => task.key).join(',')}`).join('|');
}
