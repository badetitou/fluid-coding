import type { Task } from '@fluid-coding/contracts';

export interface ParentOption {
  key: string;
  label: string;
}

/** Tasks that have sub-tasks, as options for the parent selector: the nesting is derived by the server. */
export function parentOptions(tasks: readonly Task[]): ParentOption[] {
  return tasks
    .filter((task) => task.children.length > 0)
    .map((task) => ({ key: task.key, label: `${task.key} · ${task.title} (${task.children.length})` }));
}
