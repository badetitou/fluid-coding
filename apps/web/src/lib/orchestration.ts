import type { Orchestration, Task } from '@fluid-coding/contracts';

/** The setting as the board shows it: absent means off. */
export function orchestrationOf(value: Orchestration | undefined): Orchestration {
  return value ?? 'off';
}

export function orchestrationLabel(value: Orchestration | undefined): string {
  return orchestrationOf(value) === 'stacked' ? 'Run sub-tasks one by one' : 'Run sub-tasks one by one (off)';
}

/** The value a press on the switch asks for. */
export function toggledOrchestration(value: Orchestration | undefined): Orchestration {
  return orchestrationOf(value) === 'stacked' ? 'off' : 'stacked';
}

/**
 * A patch answers with the task alone; the parent's sub-task fields are derived by the list
 * endpoint. Keep them from the copy on the board, or the card loses its chain until a reload.
 */
export function withNesting(updated: Task, previous: Task): Task {
  return {
    ...updated,
    childItems: previous.childItems,
    childCounts: previous.childCounts,
    parentTitle: previous.parentTitle,
    parentStatus: previous.parentStatus,
  };
}

export function orchestrationError(cause: unknown): string {
  return `Could not save: ${cause instanceof Error ? cause.message : 'unknown error'}`;
}

/** Runs a save and returns the message to show, or null when it worked: a failure is never swallowed. */
export async function saveOrchestration(save: () => Promise<void>): Promise<string | null> {
  try {
    await save();
    return null;
  } catch (cause) {
    return orchestrationError(cause);
  }
}
