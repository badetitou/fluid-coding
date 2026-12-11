import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { anySessionRunning } from '../../lib/agentWorkbench';

/**
 * The dock History frames every conversation the agent is writing in right now. A summary's own
 * `running` flag covers runs this dock did not start (Start work, task intake, another tab, an
 * earlier run still going); the open conversation also beams from the live turn, because the list
 * refreshes on its own cadence and can lag behind the run the viewer just sent.
 */
export const historyBeamRuns = (
  session: Pick<ChatSessionSummary, 'id' | 'running'>,
  activeId: string | null,
  activeRunning: boolean,
): boolean => session.running || (activeRunning && session.id === activeId);

/**
 * The visible list re-reads itself while a run is in flight, so a background conversation stops
 * beaming the moment it settles. Nothing is polled once every conversation is idle.
 */
export const historyNeedsRefresh = (
  sessions: readonly ChatSessionSummary[],
  activeRunning: boolean,
): boolean => activeRunning || anySessionRunning(sessions);

/** The issue a conversation works on, as shown in a row ("#314"); null for a local task without a number. */
export const issueLabelOf = (taskKey: string): string | null => {
  const match = /[#:](\d+)$/.exec(taskKey);
  return match ? `#${match[1]}` : null;
};

/** The title without the "Implement task github:owner/repo#N — " prefix that the task intake adds. */
export const condensedTitle = (title: string): string =>
  title.replace(/^Implement task \S+#\d+\s+[—–-]\s+/, '');

/** Whole seconds between a run's start and its end; null when either is unknown or out of order. */
export const runSeconds = (startedAt: string | undefined, endedAt: string): number | null => {
  if (!startedAt) return null;
  const seconds = Math.round((Date.parse(endedAt) - Date.parse(startedAt)) / 1000);
  return Number.isFinite(seconds) && seconds >= 0 ? seconds : null;
};

/** "18s", "2m", "1m 42s": short enough for a row. */
export const formatRunTime = (seconds: number): string => {
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  return rest === 0 ? `${minutes}m` : `${minutes}m ${rest}s`;
};

/** Running and waiting runs are live: their row is the card, not a line. */
export const isLiveRun = (runState: ChatSessionSummary['runState']): boolean =>
  runState === 'running' || runState === 'waiting';
