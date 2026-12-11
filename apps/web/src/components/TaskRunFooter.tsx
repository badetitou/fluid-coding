import { useElapsed } from '../hooks/useElapsed';
import type { TaskRun } from '../lib/taskRun';
import { RunCounters } from './RunCounters';
import { TaskRunPill } from './TaskRunPill';

interface TaskRunFooterProps {
  run: TaskRun;
  taskTitle: string;
}

/** The card footer: the agent state pill on the left; tool counters and, while moving, the live timer on the right. */
export function TaskRunFooter({ run, taskTitle }: TaskRunFooterProps) {
  const elapsed = useElapsed(run.startedAt, run.state === 'running');
  return (
    <div className="flex min-w-0 flex-wrap items-center justify-between gap-x-2 gap-y-1">
      <TaskRunPill run={run} taskTitle={taskTitle} />
      <span className="flex min-w-0 shrink-0 items-center gap-2">
        <RunCounters tools={run.tools} />
        {run.state === 'running' && elapsed ? (
          <time className="font-mono text-xs text-muted-foreground tabular-nums" dateTime={run.startedAt} title="Time since the run started">
            {elapsed}
          </time>
        ) : null}
      </span>
    </div>
  );
}
