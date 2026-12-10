import type { Now } from '@fluid-coding/contracts';
import { Fold } from './Fold';
import { Panel } from '../Panel';
import { CircleAlert } from 'lucide-react';
import { Alert, AlertDescription } from '../ui/alert';
import { Button } from '../ui/button';
import { Separator } from '../ui/separator';
import { WorkingAgent } from './WorkingAgent';
import { WorkingTask } from './WorkingTask';

interface WorkingBlockProps {
  agent: Now['currentAgent'];
  task: Now['currentTask'];
  /** The `currentAgent` source error, when reading the sessions failed. */
  error: string | null;
  nowMs: number;
  onOpenConversation: (sessionId: string) => void;
  onRetry: () => void;
}

/** Block 1: the current agent run and the current task, one panel; folds to a line when both are absent. */
export function WorkingBlock({
  agent,
  task,
  error,
  nowMs,
  onOpenConversation,
  onRetry,
}: WorkingBlockProps) {
  if (!agent && !task && !error) {
    return <Fold title="Working" text="No agent run and no task in progress." />;
  }
  return (
    <Panel title="Working" className="min-w-0">
      <div className="flex flex-col gap-3.5">
        {error ? (
          <Alert variant="destructive" className="grid-cols-[1rem_1fr_auto] items-center px-3 py-2">
            <CircleAlert />
            <AlertDescription className="text-destructive [overflow-wrap:anywhere]">{error}</AlertDescription>
            <Button variant="outline" size="sm" onClick={onRetry}>
              Retry
            </Button>
          </Alert>
        ) : null}
        {agent ? (
          <WorkingAgent agent={agent} nowMs={nowMs} onOpenConversation={onOpenConversation} />
        ) : null}
        {agent && task ? <Separator /> : null}
        {task ? <WorkingTask task={task} /> : null}
      </div>
    </Panel>
  );
}
