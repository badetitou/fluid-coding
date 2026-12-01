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

/** Handoff from a task chat list (or Home) to the dock: open an existing conversation, no work started. */
export const conversationHandoffEvent = 'fluid:conversation-handoff';

export interface ConversationHandoff {
  conversationId: string;
}

let pendingConversation: ConversationHandoff | null = null;

export function announceConversationHandoff(detail: ConversationHandoff): void {
  // The dock may be closed when the user opens a chat; keep the handoff until it mounts.
  pendingConversation = detail;
  window.dispatchEvent(new CustomEvent<ConversationHandoff>(conversationHandoffEvent, { detail }));
}

/** Read and clear the conversation opening waiting for a dock that was not mounted yet. */
export function takePendingConversationHandoff(): ConversationHandoff | null {
  const handoff = pendingConversation;
  pendingConversation = null;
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

/**
 * Home and Board "New task": open the agent panel with Create a task selected and focused. The opener
 * is remembered so closing the panel can give focus back to it.
 */
export const newTaskEvent = 'fluid:new-task';

let pendingNewTask = false;
let newTaskOpener: HTMLElement | null = null;

export function announceNewTask(): void {
  const active = document.activeElement;
  newTaskOpener = active instanceof HTMLElement && active !== document.body ? active : null;
  // The panel may be closed when the button is pressed; keep the request until it mounts.
  pendingNewTask = true;
  window.dispatchEvent(new Event(newTaskEvent));
}

/** Read and clear a New task request waiting for a panel that was not mounted at announcement time. */
export function takePendingNewTask(): boolean {
  const waiting = pendingNewTask;
  pendingNewTask = false;
  return waiting;
}

/** The control that asked for the panel, once; cleared so a later close falls back to the toggle. */
export function takeNewTaskOpener(): HTMLElement | null {
  const opener = newTaskOpener;
  newTaskOpener = null;
  return opener;
}

/** Home patch "Review": open the dock on its Changes tab, where a patch is reviewed and applied. */
export const showChangesEvent = 'fluid:show-changes';

let pendingShowChanges = false;

export function announceShowChanges(): void {
  // The dock may be closed; keep the request until it mounts.
  pendingShowChanges = true;
  window.dispatchEvent(new Event(showChangesEvent));
}

/** Read and clear a Changes request waiting for a dock that was not mounted yet. */
export function takePendingShowChanges(): boolean {
  const waiting = pendingShowChanges;
  pendingShowChanges = false;
  return waiting;
}

/** Fired when the panel created an issue, so Home and the Board reload what they show. */
export const taskCreatedEvent = 'fluid:task-created';

export function announceTaskCreated(): void {
  window.dispatchEvent(new Event(taskCreatedEvent));
}
