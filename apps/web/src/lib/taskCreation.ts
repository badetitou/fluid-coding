import type { Task, TaskDraft, TaskIntakeSetItem } from '@fluid-coding/contracts';
import { bodyWithSubtasks } from './taskIntake';
import { setCreationOrder, setIssueBody } from './taskSet';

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

/**
 * A proposed set was partly created: `created` lists the issues that exist, so the caller must not
 * retry the whole set (that would duplicate them). The failing issue is named for the user.
 */
export class SetCreationError extends Error {
  readonly created: Task[];

  constructor(created: Task[], failedTitle: string, cause: unknown) {
    const reason = cause instanceof Error ? cause.message : 'unknown error';
    super(`Created ${created.length} of the set's issues; "${failedTitle}" failed: ${reason}`);
    this.name = 'SetCreationError';
    this.created = created;
  }
}

/**
 * Creates a proposed set, parents first. Each issue goes where a single issue would (`auto`: the
 * connected forge, else the local board). A child is attached to its parent's key when the parent
 * landed locally or on GitHub: the server then makes it a real child task or a native sub-issue.
 * GitLab has no sub-issue link yet, so a child of a GitLab parent names the parent in its body.
 */
export async function createTaskSet(creator: TaskCreator, items: TaskIntakeSetItem[]): Promise<Task[]> {
  const titles = new Map(items.map((item) => [item.ref, item.title]));
  const created = new Map<string, Task>();
  const tasks: Task[] = [];
  for (const item of setCreationOrder(items)) {
    const parent = item.parent ? created.get(item.parent) : undefined;
    if (item.parent && !parent) throw new Error(`the parent of '${item.title}' was not created`);
    const attachTo = parent && (parent.source === 'local' || parent.source === 'github') ? parent : undefined;
    const linked = parent && !attachTo && item.parent ? { ...item, related: [...new Set([...item.related, item.parent])] } : item;
    try {
      const task = await creator.createTask({
        title: item.title,
        body: setIssueBody(linked, titles),
        source: attachTo?.source ?? 'auto',
        labels: [],
        ...(attachTo ? { parent: attachTo.key } : {}),
      });
      created.set(item.ref, task);
      tasks.push(task);
    } catch (cause) {
      throw new SetCreationError(tasks, item.title, cause);
    }
  }
  return tasks;
}
