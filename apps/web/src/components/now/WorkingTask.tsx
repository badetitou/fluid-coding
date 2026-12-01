import { useState } from 'react';
import { Link } from 'react-router-dom';
import { taskStatusLabels, type Now } from '@fluid-coding/contracts';
import { diffHref, shortWorktree } from '../../pages/now/model';
import { taskNumber } from '../../layout/reviewScope';
import { Disclosure } from '../Disclosure';
import { Pill, type PillTone } from '../Pill';

type Task = NonNullable<Now['currentTask']>;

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

/** The task half of the Working block: title, status, branch, worktree, diff link. */
export function WorkingTask({ task }: { task: Task }) {
  const pill = STATUS_PILL[task.status] ?? {
    tone: 'neutral' as const,
    label: taskStatusLabels[task.status],
  };
  return (
    <div className="now-task">
      <p className="now-task-title">
        <code className="now-key">{taskNumber(task.key)}</code> {task.title}
      </p>
      <div className="now-task-status">
        <Pill tone={pill.tone} dot mono={false}>
          {pill.label}
        </Pill>
        {task.milestone ? <span className="now-muted">milestone {task.milestone}</span> : null}
      </div>
      <dl className="now-kv">
        <dt>Branch</dt>
        <dd>{task.branch ? <code>{task.branch}</code> : '—'}</dd>
      </dl>
      {task.worktree ? (
        <Disclosure>
          <dl className="now-kv">
            <dt>Worktree</dt>
            <dd><WorktreeValue worktree={task.worktree} /></dd>
          </dl>
        </Disclosure>
      ) : null}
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
