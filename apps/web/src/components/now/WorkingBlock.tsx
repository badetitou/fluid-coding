import type { Now } from '@fluid-coding/contracts';
import { Fold } from './Fold';
import { Panel } from '../Panel';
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
    <Panel title="Working" className="now-block now-block-working">
      {error ? (
        <div className="now-error">
          <p role="alert">{error}</p>
          <button type="button" className="btn" onClick={onRetry}>
            Retry
          </button>
        </div>
      ) : null}
      {agent ? (
        <WorkingAgent agent={agent} nowMs={nowMs} onOpenConversation={onOpenConversation} />
      ) : null}
      {task ? <WorkingTask task={task} /> : null}
    </Panel>
  );
}
