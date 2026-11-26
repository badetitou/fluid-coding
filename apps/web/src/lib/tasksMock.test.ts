import { taskDraftSchema } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { tasks } from '../mock/tasks';
import { buildLocalTask, filterTasks } from './tasksMock';

describe('filterTasks', () => {
  it('returns everything for an empty query', () => {
    expect(filterTasks(tasks, {})).toHaveLength(tasks.length);
  });
  it('filters by search text case-insensitively', () => {
    const hit = filterTasks(tasks, { search: 'TASK TRACKING' });
    expect(hit.length).toBeGreaterThan(0);
    expect(filterTasks(tasks, { search: 'zzz-no-match' })).toEqual([]);
  });
  it('filters by status and label', () => {
    expect(filterTasks(tasks, { statuses: ['in_progress'] }).every((t) => t.status === 'in_progress')).toBe(true);
    expect(filterTasks(tasks, { labels: ['tasks'] }).every((t) => t.labels.includes('tasks'))).toBe(true);
  });
});

describe('buildLocalTask', () => {
  it('numbers after the highest local task and starts in todo', () => {
    const max = Math.max(...tasks.filter((t) => t.source === 'local').map((t) => t.number ?? 0));
    const task = buildLocalTask(
      taskDraftSchema.parse({ title: 'x' }),
      tasks,
      '2026-01-01T00:00:00Z',
    );
    expect(task.number).toBe(max + 1);
    expect(task.key).toBe(`local:${max + 1}`);
    expect(task.status).toBe('todo');
  });
});
