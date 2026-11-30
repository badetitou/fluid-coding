import { useState } from 'react';
import type { Task, TaskBrief, TaskPatch } from '@fluid-coding/contracts';
import { acceptanceProgress, autoworkDisabledReason } from '../lib/tasks';
import { takesMergeConflictFix } from '../lib/mergeConflict';
import { takesReviewComment } from '../lib/taskComment';
import { MergeConflictFixButton } from './MergeConflictFixButton';
import { TaskChats } from './TaskChats';
import { TaskPullRequests } from './TaskPullRequests';
import { TaskReviewComment } from './TaskReviewComment';

interface TaskDetailProps {
  task: Task;
  brief: TaskBrief | null;
  onMove: (key: string, patch: TaskPatch) => void;
  onStart: (key: string) => void;
  onReview: (task: Task) => void;
  onAnalyse: (task: Task) => void;
  onComment: (key: string, comment: string) => void;
}

export function TaskDetail({ task, brief, onMove, onStart, onReview, onAnalyse, onComment }: TaskDetailProps) {
  const [copied, setCopied] = useState(false);
  const autoworkReason = autoworkDisabledReason(task.source);
  return (
    <aside className="task-detail panel">
      <div className="panel-head">
        <div className="panel-heading">
          <p className="eyebrow">Task brief · {task.source}</p>
          <h2 className="panel-title">{task.title}</h2>
        </div>
        <span className="task-detail-id">#{task.number ?? '?'}</span>
      </div>
      <div className="panel-body">
        {brief ? (
          <>
            <p className="task-brief-context">{brief.context || 'No context yet.'}</p>
            <div className="task-brief-meta">
              <span className="chip">{brief.branch}</span>
              <span className="chip">{brief.commitFooter}</span>
              <span className="chip">{acceptanceProgress(brief)} criteria</span>
            </div>
            <h3 className="task-detail-subtitle">Acceptance criteria</h3>
            <ul className="task-criteria">
              {brief.acceptance.map((item) => (
                <li key={item.text} data-done={item.done}>
                  {item.done ? '✓' : '□'} {item.text}
                </li>
              ))}
            </ul>
            <h3 className="task-detail-subtitle">Agent handoff</h3>
            <div className="kv-list">
              <div className="kv">
                <span>Read</span>
                <code>{brief.filesToRead.join(', ') || '—'}</code>
              </div>
              <div className="kv">
                <span>Check</span>
                <code>{brief.commands.join(' · ') || '—'}</code>
              </div>
              <div className="kv">
                <span>Rules</span>
                <code>{brief.rules.join(' · ') || '—'}</code>
              </div>
            </div>
          </>
        ) : (
          <p className="muted">Building the brief…</p>
        )}
        <TaskChats taskKey={task.key} />
        {task.source === 'github' ? <TaskPullRequests taskKey={task.key} /> : null}
        {takesReviewComment(task) ? <TaskReviewComment onSend={(text) => onComment(task.key, text)} /> : null}
        {task.links.pullRequests.map((url) => (
          <a key={url} className="brief-link" href={url} target="_blank" rel="noreferrer">
            Open pull request ↗
          </a>
        ))}
      </div>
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
          onClick={() => onMove(task.key, { autowork: !task.autowork })}
          disabled={autoworkReason !== null}
          title={autoworkReason ?? 'When enabled, the global autowork queue can start this task when no agent is running.'}
        >
          {task.autowork ? 'Autowork on' : 'Set autowork'}
        </button>
        <button
          type="button"
          className="btn btn-small"
          onClick={() => onStart(task.key)}
          title="Create an isolated worktree and run the Fluid Agent on this brief"
        >
          Start work
        </button>
        {takesMergeConflictFix(task) ? <MergeConflictFixButton taskKey={task.key} /> : null}
        {task.status === 'in_review' && task.branch ? (
          <>
            <button
              type="button"
              className="btn btn-primary btn-small"
              onClick={() => onReview(task)}
              title="Scope the views to this worktree and open the changes"
            >
              Review changes
            </button>
            <button
              type="button"
              className="btn btn-small"
              onClick={() => onAnalyse(task)}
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
            onClick={() => onMove(task.key, { status: 'in_review' })}
          >
            Send to review
          </button>
        ) : null}
      </div>
    </aside>
  );
}
