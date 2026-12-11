import { agentRunStartedEvent, agentTurnFinishedEvent, taskWorkStartedEvent } from './agentEvents';
import type { ChatRunState, ChatSessionSummary, RunStep, ToolCounts } from '@fluid-coding/contracts';

/** The run a Board card shows: the server's state of the task's newest conversation (#207). */
export interface TaskRun {
  /** `finished` is the view-model state of an idle conversation that left a message: no timer, no live read. */
  state: Exclude<ChatRunState, 'idle'> | 'finished';
  conversationId: string;
  /** The agent of the conversation (for the expanded card). */
  agent: string;
  /** The end of the last message, for the activity panel. May be empty. */
  tail: string;
  /** When the last turn started (ISO); the elapsed timer counts from here. */
  startedAt?: string;
  /** The model the last run asked for; absent when the provider ran on its default. */
  model?: string;
  /** Tool calls of the last run: total, reads/searches, edits/commands. */
  tools: ToolCounts;
  /** The last few tool calls of the run, newest last. */
  steps: RunStep[];
}

export type TaskRunsByKey = Record<string, TaskRun>;

/**
 * Keeps, per task, the newest conversation only. A run that is not idle keeps its server state; an
 * idle one with a last message becomes `finished`, so its card keeps the message and Open. Nothing is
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
    const state = session.runState === 'idle' ? 'finished' : session.runState;
    if (state !== 'finished' || session.lastMessageTail.trim() !== '') runs[key] = {
      state,
      conversationId: session.id,
      agent: session.agent,
      tail: session.lastMessageTail,
      startedAt: session.lastRunStartedAt,
      model: session.lastRunModel,
      tools: session.lastRunTools,
      steps: session.lastRunSteps,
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
  finished: 'Run finished',
};

export const runTones: Record<TaskRun['state'], 'accent' | 'warn' | 'danger'> = {
  running: 'accent',
  waiting: 'warn',
  failed: 'danger',
  finished: 'accent',
};

/** Display names of the built-in agents, as the settings list their providers. */
const agentNames: Record<string, string> = { 'claude-code': 'Claude', codex: 'Codex', opencode: 'opencode' };

/** The card's stable agent label: the provider's name, then the model when the run named one. */
export function runAgentLabel(run: Pick<TaskRun, 'agent' | 'model'>): string {
  const name = agentNames[run.agent] ?? run.agent;
  return run.model ? `${name} · ${run.model}` : name;
}

/**
 * Calls `reload` when the Board's run list may have changed: work started, the dock sent a message, a
 * turn ended, or the tab came back to the front. Returns the unsubscribe.
 */
export function onRunsMayHaveChanged(
  target: Pick<EventTarget, 'addEventListener' | 'removeEventListener'>,
  doc: Pick<Document, 'addEventListener' | 'removeEventListener' | 'visibilityState'>,
  reload: () => void,
): () => void {
  const names = [agentTurnFinishedEvent, taskWorkStartedEvent, agentRunStartedEvent];
  const onVisible = () => {
    if (doc.visibilityState === 'visible') reload();
  };
  names.forEach((name) => target.addEventListener(name, reload));
  doc.addEventListener('visibilitychange', onVisible);
  return () => {
    names.forEach((name) => target.removeEventListener(name, reload));
    doc.removeEventListener('visibilitychange', onVisible);
  };
}
