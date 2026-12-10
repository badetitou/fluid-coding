import { useState } from 'react';
import type { Task, TaskBrief, TaskPatch } from '@fluid-coding/contracts';
import { Check, Copy, Play } from 'lucide-react';
import { autoworkDisabledReason } from '../lib/tasks';
import { Button } from './ui/button';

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
    <footer className="flex flex-wrap items-center justify-end gap-2 border-t px-3.5 py-3">
      <Button
        variant="outline"
        size="sm"
        onClick={() => {
          if (!brief) return;
          void navigator.clipboard?.writeText(brief.branch).then(() => setCopied(true));
        }}
        disabled={!brief}
      >
        {copied ? <Check /> : <Copy />}
        {copied ? 'Copied' : 'Copy branch'}
      </Button>
      <Button
        variant="outline"
        size="sm"
        aria-pressed={task.autowork}
        onClick={() => handlers.onMove(task.key, { autowork: !task.autowork })}
        disabled={autoworkReason !== null}
        title={autoworkReason ?? 'When enabled, the global autowork queue can start this task when no agent is running.'}
      >
        {task.autowork ? 'Autowork on' : 'Set autowork'}
      </Button>
      <Button
        variant="outline"
        size="sm"
        onClick={() => handlers.onStart(task.key)}
        title="Create an isolated worktree and run the Fluid Agent on this brief"
      >
        <Play /> Start work
      </Button>
      {task.status === 'in_review' && task.branch ? (
        <>
          <Button size="sm" onClick={() => handlers.onReview(task)} title="Open Review scoped to this task's worktree">
            Review
          </Button>
          <Button variant="outline" size="sm" onClick={() => handlers.onAnalyse(task)} title="Scope the views to this worktree and inspect the agent run">
            Analyse run
          </Button>
        </>
      ) : null}
      {task.source === 'local' ? (
        <Button size="sm" onClick={() => handlers.onMove(task.key, { status: 'in_review' })}>
          Send to review
        </Button>
      ) : null}
    </footer>
  );
}
