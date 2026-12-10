import { useState } from 'react';
import { Link } from 'react-router-dom';
import { taskStatusLabels, type Now } from '@fluid-coding/contracts';
import { diffHref, shortWorktree } from '../../pages/now/model';
import { taskNumber } from '../../layout/reviewScope';
import { Check, ChevronRight, Copy } from 'lucide-react';
import { Button } from '../ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '../ui/collapsible';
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
    <div className="flex min-w-0 flex-col gap-2.5">
      <p className="text-lg font-bold [overflow-wrap:anywhere]">
        <code className="text-primary [overflow-wrap:anywhere]">{taskNumber(task.key)}</code> {task.title}
      </p>
      <div className="flex flex-wrap items-center gap-2.5">
        <Pill tone={pill.tone} dot mono={false}>
          {pill.label}
        </Pill>
        {task.milestone ? <span className="text-sm text-muted-foreground">milestone {task.milestone}</span> : null}
      </div>
      <dl className="grid grid-cols-[96px_minmax(0,1fr)] gap-x-3 gap-y-1">
        <dt className="text-muted-foreground">Branch</dt>
        <dd className="min-w-0 [overflow-wrap:anywhere]">{task.branch ? <code>{task.branch}</code> : '—'}</dd>
      </dl>
      {task.worktree ? (
        <Collapsible className="group/tree">
          <CollapsibleTrigger className="flex items-center gap-1.5 rounded-sm text-sm font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring">
            <ChevronRight className="size-3.5 transition-transform group-data-[state=open]/tree:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
            Details
          </CollapsibleTrigger>
          <CollapsibleContent className="mt-2">
            <dl className="grid grid-cols-[96px_minmax(0,1fr)] gap-x-3 gap-y-1">
              <dt className="text-muted-foreground">Worktree</dt>
              <dd className="min-w-0 [overflow-wrap:anywhere]"><WorktreeValue worktree={task.worktree} /></dd>
            </dl>
          </CollapsibleContent>
        </Collapsible>
      ) : null}
      {task.worktree ? (
        <div>
          <Button asChild size="sm">
            <Link to={diffHref(task.worktree)}>Review</Link>
          </Button>
        </div>
      ) : null}
    </div>
  );
}

function WorktreeValue({ worktree }: { worktree: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <span className="inline-flex max-w-full min-w-0 flex-wrap items-center gap-2">
      <code className="[overflow-wrap:anywhere]" title={worktree}>{shortWorktree(worktree)}</code>
      <Button variant="outline" size="xs" onClick={() => void copyText(worktree).then(setCopied)}>
        {copied ? <Check /> : <Copy />}
        {copied ? 'Copied' : 'Copy'}
      </Button>
    </span>
  );
}
