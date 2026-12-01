import { announceConversationHandoff } from '../lib/agentEvents';
import { runLabels, runTones, type TaskRun } from '../lib/taskRun';

interface TaskRunPillProps {
  run: TaskRun;
  taskTitle: string;
}

/** The card's agent state (#207). A click opens the task's conversation in the dock. */
export function TaskRunPill({ run, taskTitle }: TaskRunPillProps) {
  const label = runLabels[run.state];
  const action = `${label}: open the conversation of ${taskTitle}`;
  return (
    <button
      type="button"
      className={`pill pill-${runTones[run.state]} has-dot task-run-pill`}
      data-run={run.state}
      aria-label={action}
      title={action}
      onClick={() => announceConversationHandoff({ conversationId: run.conversationId })}
    >
      <span className="task-run-pill-label">{label}</span>
    </button>
  );
}
