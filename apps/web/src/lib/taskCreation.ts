import type { Task, TaskDraft } from '@fluid-coding/contracts';
import { bodyWithSubtasks } from './taskIntake';

/** The one call creation needs; the real `api` and test fakes both satisfy it. */
export interface TaskCreator {
  createTask(draft: TaskDraft): Promise<Task>;
}

/**
 * The parent issue was created, but a local sub-task failed afterwards. Callers must not retry the
 * whole creation (that would duplicate the parent): they show `parent` and report the failure.
 */
export class SubtaskCreationError extends Error {
  readonly parent: Task;

  constructor(parent: Task, cause: unknown) {
    const reason = cause instanceof Error ? cause.message : 'unknown error';
    super(`Created ${parent.key}, but a sub-task failed: ${reason}`);
    this.name = 'SubtaskCreationError';
    this.parent = parent;
  }
}

/**
 * Creates an issue with its sub-tasks, shared by the Board form and the Home composer.
 * The body gets the sub-tasks as a checklist (forge issues have no sub-task API yet); local issues
 * also get real child tasks through `parent`.
 */
export async function createTaskWithSubtasks(
  creator: TaskCreator,
  draft: TaskDraft,
  subtasks: string[] = [],
): Promise<Task> {
  const created = await creator.createTask({ ...draft, body: bodyWithSubtasks(draft.body, subtasks) });
  if (created.source !== 'local') return created;
  for (const subtask of subtasks) {
    try {
      await creator.createTask({ title: subtask, body: '', source: 'local', parent: created.key, labels: [] });
    } catch (cause) {
      throw new SubtaskCreationError(created, cause);
    }
  }
  return created;
}
