import { ChevronRight } from 'lucide-react';
import { announceConversationHandoff } from '../lib/agentEvents';
import type { TaskRun } from '../lib/taskRun';
import { Button } from './ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from './ui/collapsible';

interface TaskRunActivityProps {
  run: TaskRun;
}

/** The expandable activity of a card: the agent, the end of its last message, and Open in the dock. */
export function TaskRunActivity({ run }: TaskRunActivityProps) {
  const tail = run.tail.trim();
  return (
    <Collapsible className="group/activity grid gap-1.5" data-slot="task-run-activity">
      <CollapsibleTrigger className="flex items-center gap-1 justify-self-start rounded-sm text-xs text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
        <ChevronRight className="size-3 transition-transform group-data-[state=open]/activity:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
        Activity
      </CollapsibleTrigger>
      <CollapsibleContent className="grid gap-2 border-t border-line-soft pt-2 data-[state=open]:animate-in data-[state=open]:fade-in-0 motion-reduce:animate-none">
        <p className="text-xs font-medium text-muted-foreground [overflow-wrap:anywhere]">{run.agent}</p>
        <p className="line-clamp-6 text-sm [overflow-wrap:anywhere]">{tail || 'No message yet.'}</p>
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
