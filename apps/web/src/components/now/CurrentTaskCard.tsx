import { useState } from 'react';
import { Link } from 'react-router-dom';
import { taskStatusLabels, type Now } from '@fluid-coding/contracts';
import { shortWorktree } from '../../pages/now/model';
import { changesHref } from '../../pages/changes/model';
import { EmptyState } from '../EmptyState';
import { Panel } from '../Panel';
import { Pill, type PillTone } from '../Pill';

type Task = NonNullable<Now['currentTask']>;

interface CurrentTaskCardProps {
  task: Task | null;
  nextTaskKey: string | null;
}

const TITLE = (
  <>
    <span className="now-marker">2</span> Current task
  </>
);

const STATUS_PILL: Partial<Record<Task['status'], { tone: PillTone; label: string }>> = {
  in_progress: { tone: 'accent', label: 'in progress' },
  in_review: { tone: 'violet', label: 'in review' },
};

/** Copies text; resolves false when the clipboard is unavailable or refuses. */
async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

export function CurrentTaskCard({ task, nextTaskKey }: CurrentTaskCardProps) {
  return (
    <Panel title={TITLE} className="now-card">
      {task ? (
        <TaskFields task={task} />
      ) : (
        <EmptyState
          title="No task in progress."
          detail={nextTaskKey ? 'Start work from the next task card.' : 'Nothing in todo.'}
        />
      )}
    </Panel>
  );
}

function TaskFields({ task }: { task: Task }) {
  const pill = STATUS_PILL[task.status] ?? {
    tone: 'neutral' as const,
    label: taskStatusLabels[task.status],
  };
  return (
    <div className="now-task">
      <p className="now-task-title">
        <code className="now-key">{task.key}</code> {task.title}
      </p>
      <div className="now-task-status">
        <Pill tone={pill.tone} dot mono={false}>
          {pill.label}
        </Pill>
      </div>
      <dl className="now-kv">
        <dt>Milestone</dt>
        <dd>{task.milestone ?? '—'}</dd>
        <dt>Branch</dt>
        <dd>{task.branch ? <code>{task.branch}</code> : '—'}</dd>
        <dt>Worktree</dt>
        <dd>{task.worktree ? <WorktreeValue worktree={task.worktree} /> : '—'}</dd>
      </dl>
      <p className="now-deferred">changed files: not available yet</p>
      <p className="now-deferred">checkpoint: not available yet</p>
      {task.worktree ? (
        <div className="now-actions">
          <Link className="btn btn-primary btn-small" to={diffHref(task.worktree)}>
            Review
          </Link>
        </div>
      ) : null}
    </div>
  );
}

function WorktreeValue({ worktree }: { worktree: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <span className="now-worktree">
      <code title={worktree}>{shortWorktree(worktree)}</code>
      <button
        type="button"
        className="btn now-copy"
        onClick={() => void copyText(worktree).then(setCopied)}
      >
        {copied ? 'Copied' : 'Copy'}
      </button>
    </span>
  );
}
