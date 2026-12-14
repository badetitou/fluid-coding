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

/** The options plus, when the URL parent matches none, the key itself so the select still shows it. */
export function optionsWithSelected(options: readonly ParentOption[], value: string): ParentOption[] {
  if (!value || options.some((option) => option.key === value)) return [...options];
  return [...options, { key: value, label: value }];
}
