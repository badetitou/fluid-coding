import { ChevronRight } from 'lucide-react';
import { announceConversationHandoff } from '../lib/agentEvents';
import type { TaskRun } from '../lib/taskRun';
import { RunTimeline } from './RunTimeline';
import { Button } from './ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from './ui/collapsible';

interface TaskRunActivityProps {
  run: TaskRun;
  /** Kept per task by the board, so a card moving column keeps its panel open. */
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

/** The expandable activity of a card: the agent, model, recent tool calls (or the end of the last message), and Open in the dock. */
export function TaskRunActivity({ run, open, onOpenChange }: TaskRunActivityProps) {
  const tail = run.tail.trim();
  return (
    <Collapsible open={open} onOpenChange={onOpenChange} className="group/activity grid gap-1.5" data-slot="task-run-activity">
      <CollapsibleTrigger data-slot="task-run-activity-trigger" className="flex items-center gap-1 justify-self-start rounded-sm text-xs text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
        <ChevronRight className="size-3 transition-transform group-data-[state=open]/activity:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
        Activity
      </CollapsibleTrigger>
      <CollapsibleContent className="grid gap-2 border-t border-line-soft pt-2 data-[state=open]:animate-in data-[state=open]:fade-in-0 motion-reduce:animate-none">
        <p className="truncate text-xs font-medium text-muted-foreground" title={run.agent}>{run.agent}</p>
        {run.model ? <p className="truncate text-xs text-muted-foreground" title={run.model}>{run.model}</p> : null}
        {run.steps.length > 0 ? (
          <RunTimeline steps={run.steps} live={run.state === 'running'} />
        ) : (
          <p className="line-clamp-6 text-sm [overflow-wrap:anywhere]">{tail || 'No message yet.'}</p>
        )}
        <Button
          size="xs"
          variant="secondary"
          className="justify-self-end"
          onClick={() => announceConversationHandoff({ conversationId: run.conversationId })}
        >
          Open
        </Button>
      </CollapsibleContent>
    </Collapsible>
  );
}
