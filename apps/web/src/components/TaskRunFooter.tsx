import { useElapsed } from '../hooks/useElapsed';
import type { TaskRun } from '../lib/taskRun';
import { TaskRunPill } from './TaskRunPill';

interface TaskRunFooterProps {
  run: TaskRun;
  taskTitle: string;
}

/** The card footer: the agent state pill and, while the run is moving, its live timer. */
export function TaskRunFooter({ run, taskTitle }: TaskRunFooterProps) {
  const elapsed = useElapsed(run.startedAt, run.state === 'running');
  return (
    <div className="flex min-w-0 items-center justify-between gap-2">
      <TaskRunPill run={run} taskTitle={taskTitle} />
      {run.state === 'running' && elapsed ? (
        <time className="font-mono text-xs text-muted-foreground tabular-nums" dateTime={run.startedAt} title="Time since the run started">
          {elapsed}
        </time>
      ) : null}
    </div>
  );
}
