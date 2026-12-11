import type { ChatRunState, ChatSessionSummary } from '@fluid-coding/contracts';

/** The run a Board card shows: the server's state of the task's newest conversation (#207). */
export interface TaskRun {
  state: Exclude<ChatRunState, 'idle'>;
  conversationId: string;
  /** The agent of the conversation (for the expanded card). */
  agent: string;
  /** The end of the last message, for the activity panel. May be empty. */
  tail: string;
  /** When the last turn started (ISO); the elapsed timer counts from here. */
  startedAt?: string;
}

export type TaskRunsByKey = Record<string, TaskRun>;

/**
 * Keeps, per task, the newest conversation only, and only when its run is not idle. Nothing is
 * derived from turns here: `runState` comes computed from the server.
 */
export function taskRuns(sessions: ChatSessionSummary[]): TaskRunsByKey {
  const newest = new Map<string, ChatSessionSummary>();
  for (const session of sessions) {
    const current = newest.get(session.taskKey);
    if (!current || session.updatedAt > current.updatedAt) newest.set(session.taskKey, session);
  }
  const runs: TaskRunsByKey = {};
  for (const [key, session] of newest) {
    if (session.runState !== 'idle') runs[key] = {
      state: session.runState,
      conversationId: session.id,
      agent: session.agent,
      tail: session.lastMessageTail,
      startedAt: session.lastRunStartedAt,
    };
  }
  return runs;
}

/** A run still moving: the board reads the list again while one is shown. */
export const hasLiveRun = (runs: TaskRunsByKey): boolean =>
  Object.values(runs).some((run) => run.state === 'running' || run.state === 'waiting');

export const runLabels: Record<TaskRun['state'], string> = {
  running: 'Running',
  waiting: 'Waiting for your answer',
  failed: 'Run failed',
};

export const runTones: Record<TaskRun['state'], 'accent' | 'warn' | 'danger'> = {
  running: 'accent',
  waiting: 'warn',
  failed: 'danger',
};
