import type { ChecksState, Task } from '@fluid-coding/contracts';
import { ExternalLink } from 'lucide-react';
import { sourceMark, taskOpenUrl } from '../lib/tasks';
import { Badge } from './ui/badge';
import { Button } from './ui/button';
import { TaskChecksIcon } from './TaskChecksIcon';

interface TaskCardHeaderProps {
  task: Task;
  checks?: ChecksState;
}

/** The top line of a card: source mark, number, CI state and the link to the issue. */
export function TaskCardHeader({ task, checks }: TaskCardHeaderProps) {
  const openUrl = taskOpenUrl(task.remoteUrl);
  const openLabel = `Open issue on ${task.source}`;
  return (
      <div className="-order-2 flex min-w-0 items-center gap-2">
        <span className="flex min-w-0 items-center gap-2 font-mono text-sm text-muted-foreground">
          <span className="text-base text-primary" title={task.source}>
            {sourceMark(task.source)}
          </span>
          #{task.number ?? '?'}
          {task.autowork && task.status === 'todo' ? (
            <Badge variant="outline" className="px-1.5 py-0 font-normal" title="Autowork queued">auto</Badge>
          ) : null}
        </span>
        {task.source === 'github' ? <TaskChecksIcon state={checks} /> : null}
        {openUrl ? (
          <Button asChild variant="ghost" size="icon-xs" className="ml-auto text-muted-foreground hover:text-primary">
            <a href={openUrl} target="_blank" rel="noreferrer" aria-label={openLabel} title={openLabel}>
              <ExternalLink />
            </a>
          </Button>
        ) : null}
      </div>
  );
}
