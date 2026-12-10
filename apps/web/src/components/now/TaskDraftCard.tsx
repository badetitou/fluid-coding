import { useEffect, useRef } from 'react';
import type { TaskIntakeDraft } from '@fluid-coding/contracts';
import { Button } from '../ui/button';
import { Card } from '../ui/card';
import { draftPreview } from '../../pages/now/taskComposer';

interface TaskDraftCardProps {
  draft: TaskIntakeDraft;
  /** True while the issue is being created: both buttons wait. */
  busy: boolean;
  onCreate(): void;
  onDiscard(): void;
}

/** The draft the agent proposed, with the only two actions: create it or drop it. */
export function TaskDraftCard({ draft, busy, onCreate, onDiscard }: TaskDraftCardProps) {
  const preview = draftPreview(draft);
  const heading = useRef<HTMLHeadingElement>(null);
  // The card mounts when a draft arrives: move focus there so the user can review it with the keyboard.
  useEffect(() => {
    heading.current?.focus();
  }, []);
  return (
    <Card role="region" aria-label="Proposed task" className="min-w-0 gap-2 border-primary/45 px-3.5 py-3 animate-in fade-in-0 slide-in-from-bottom-1 motion-reduce:animate-none">
      <h3 ref={heading} tabIndex={-1} className="text-lg font-semibold outline-none [overflow-wrap:anywhere]">{preview.title}</h3>
      {preview.bodyLines.length > 0 ? (
        <div className="grid gap-0.5 text-sm text-muted-foreground [&_p]:[overflow-wrap:anywhere]">
          {preview.bodyLines.map((line, index) => (
            <p key={`${index}-${line}`}>{line}</p>
          ))}
        </div>
      ) : null}
      {preview.subtasks.length > 0 ? (
        <ul className="list-disc pl-[18px] text-sm text-muted-foreground" aria-label="Sub-tasks">
          {preview.subtasks.map((subtask, index) => (
            <li key={`${index}-${subtask}`}>{subtask}</li>
          ))}
          {preview.moreSubtasks > 0 ? <li className="-ml-[18px] list-none">+{preview.moreSubtasks} more</li> : null}
        </ul>
      ) : null}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <small className="text-sm text-muted-foreground">Target: connected forge, else local board</small>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" disabled={busy} onClick={onDiscard}>
            Discard
          </Button>
          <Button size="sm" disabled={busy} onClick={onCreate}>
            {busy ? 'Creating…' : 'Create task'}
          </Button>
        </div>
      </div>
    </Card>
  );
}
