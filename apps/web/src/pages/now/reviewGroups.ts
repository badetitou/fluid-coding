// Pure grouping for the To review card. No React, no I/O.

export interface TaskGroup<T extends { taskKey: string }> {
  taskKey: string;
  items: T[];
}

/**
 * Groups items by `taskKey`. Groups keep the order in which their key first appears, and items
 * keep their order inside a group.
 */
export function groupByTask<T extends { taskKey: string }>(items: readonly T[]): TaskGroup<T>[] {
  const groups = new Map<string, TaskGroup<T>>();
  for (const item of items) {
    const group = groups.get(item.taskKey);
    if (group) {
      group.items.push(item);
    } else {
      groups.set(item.taskKey, { taskKey: item.taskKey, items: [item] });
    }
  }
  return [...groups.values()];
}
