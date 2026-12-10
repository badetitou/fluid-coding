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
