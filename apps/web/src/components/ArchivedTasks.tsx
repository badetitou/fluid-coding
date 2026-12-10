import type { Task } from '@fluid-coding/contracts';
import { Archive } from 'lucide-react';
import { Button } from './ui/button';
import { sourceMark } from '../lib/tasks';

interface ArchivedTasksProps {
  tasks: Task[];
  onRestore: (key: string) => void;
}

export function ArchivedTasks({ tasks, onRestore }: ArchivedTasksProps) {
  if (tasks.length === 0) {
    return (
      <p className="flex items-center gap-2 rounded-md border border-dashed px-4 py-6 text-sm text-muted-foreground">
        <Archive className="size-4" aria-hidden="true" />
        No archived tasks.
      </p>
    );
  }
  return (
    <ul className="grid gap-1.5">
      {tasks.map((task) => (
        <li key={task.key} className="flex items-center gap-3 rounded-md border bg-card px-3 py-2">
          <span className="flex shrink-0 items-center gap-2 font-mono text-sm text-muted-foreground">
            <span className="text-base text-primary">{sourceMark(task.source)}</span>#{task.number ?? '?'}
          </span>
          <span className="min-w-0 flex-1 truncate text-muted-foreground" title={task.title}>{task.title}</span>
          <Button variant="outline" size="sm" onClick={() => onRestore(task.key)}>
            Restore
          </Button>
        </li>
      ))}
    </ul>
  );
}
