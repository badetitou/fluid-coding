import { cva } from 'class-variance-authority';
import { announceConversationHandoff } from '../lib/agentEvents';
import { runLabels, type TaskRun } from '../lib/taskRun';
import { cn } from '@/lib/utils';
import { badgeVariants } from './ui/badge';

interface TaskRunPillProps {
  run: TaskRun;
  taskTitle: string;
}

const dot = cva('size-1.5 shrink-0 rounded-full bg-current', {
  variants: { state: { running: 'animate-pulse motion-reduce:animate-none', waiting: '', failed: '', finished: '' } },
});

/** The text colour of an agent state, shared by the pill, the card icon and the footer. */
export const runTone: Record<TaskRun['state'], string> = {
  running: 'text-primary',
  waiting: 'text-warning',
  failed: 'text-destructive',
  finished: 'text-muted-foreground',
};

/** The card's agent state (#207). A click opens the task's conversation in the dock. */
export function TaskRunPill({ run, taskTitle }: TaskRunPillProps) {
  const label = runLabels[run.state];
  const action = `${label}: open the conversation of ${taskTitle}`;
  return (
    <button
      type="button"
      className={cn(
        badgeVariants({ variant: 'outline' }),
        'cursor-pointer justify-self-start hover:border-current focus-visible:ring-current/40',
        runTone[run.state],
      )}
      data-run={run.state}
      aria-label={action}
      title={action}
      onClick={() => announceConversationHandoff({ conversationId: run.conversationId })}
    >
      <span className={dot({ state: run.state })} aria-hidden="true" />
      <span className="min-w-0 truncate">{label}</span>
    </button>
  );
}
