/** Handoff from the Tasks board to the agent dock. The dock reloads the durable conversation. */
export const taskWorkStartedEvent = 'fluid:task-work-started';

export interface TaskWorkStarted {
  taskKey: string;
  conversationId: string;
  branch: string;
  worktree: string;
  agent: string;
}

let pending: TaskWorkStarted | null = null;

export function announceTaskWorkStarted(detail: TaskWorkStarted): void {
  // The dock may be closed when the run starts; keep the handoff until it mounts.
  pending = detail;
  window.dispatchEvent(new CustomEvent<TaskWorkStarted>(taskWorkStartedEvent, { detail }));
}

/** Read and clear the handoff waiting for a dock that was not mounted at announcement time. */
export function takePendingTaskWork(): TaskWorkStarted | null {
  const handoff = pending;
  pending = null;
  return handoff;
}

/** Fired when an agent turn ends, so the Home page refetches its aggregate. */
export const agentTurnFinishedEvent = 'fluid:agent-turn-finished';

export function announceAgentTurnFinished(): void {
  window.dispatchEvent(new CustomEvent(agentTurnFinishedEvent));
}

/** Asks the shell to open the agent dock (Home "Open dock" when no run exists yet). */
export const openDockEvent = 'fluid:open-dock';

export function announceOpenDock(): void {
  window.dispatchEvent(new Event(openDockEvent));
}
