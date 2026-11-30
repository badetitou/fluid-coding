import { useState } from 'react';
import type { Task, TaskBrief, TaskPatch } from '@fluid-coding/contracts';
import { autoworkDisabledReason } from '../lib/tasks';

/** What the task panel's buttons and comment box do. */
export interface TaskDetailHandlers {
  onMove: (key: string, patch: TaskPatch) => void;
  onStart: (key: string) => void;
  onReview: (task: Task) => void;
  onAnalyse: (task: Task) => void;
  onComment: (key: string, comment: string) => void;
}

interface TaskDetailActionsProps {
  task: Task;
  brief: TaskBrief | null;
  handlers: TaskDetailHandlers;
}

export function TaskDetailActions({ task, brief, handlers }: TaskDetailActionsProps) {
  const [copied, setCopied] = useState(false);
  const autoworkReason = autoworkDisabledReason(task);
  return (
    <div className="panel-actions">
      <button
        type="button"
        className="btn btn-small"
        onClick={() => {
          if (!brief) return;
          void navigator.clipboard?.writeText(brief.branch).then(() => setCopied(true));
        }}
        disabled={!brief}
      >
        {copied ? 'Copied' : 'Copy branch'}
      </button>
      <button
        type="button"
        className="btn btn-small"
        onClick={() => handlers.onMove(task.key, { autowork: !task.autowork })}
        disabled={autoworkReason !== null}
        title={autoworkReason ?? 'When enabled, the global autowork queue can start this task when no agent is running.'}
      >
        {task.autowork ? 'Autowork on' : 'Set autowork'}
      </button>
      <button
        type="button"
        className="btn btn-small"
        onClick={() => handlers.onStart(task.key)}
        title="Create an isolated worktree and run the Fluid Agent on this brief"
      >
        Start work
      </button>
      {task.status === 'in_review' && task.branch ? (
        <>
          <button
            type="button"
            className="btn btn-primary btn-small"
            onClick={() => handlers.onReview(task)}
            title="Scope the views to this worktree and open the changes"
          >
            Review changes
          </button>
          <button
            type="button"
            className="btn btn-small"
            onClick={() => handlers.onAnalyse(task)}
            title="Scope the views to this worktree and inspect the agent run"
          >
            Analyse run
          </button>
        </>
      ) : null}
      {task.source === 'local' ? (
        <button
          type="button"
          className="btn btn-primary btn-small"
          onClick={() => handlers.onMove(task.key, { status: 'in_review' })}
        >
          Send to review
        </button>
      ) : null}
    </div>
  );
}
