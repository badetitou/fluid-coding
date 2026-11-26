import { useEffect, useRef } from 'react';
import type { TaskIntakeDraft } from '@fluid-coding/contracts';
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
    <section className="home-draft" aria-label="Proposed task">
      <h3 ref={heading} tabIndex={-1} className="home-draft-title">{preview.title}</h3>
      {preview.bodyLines.length > 0 ? (
        <div className="home-draft-body">
          {preview.bodyLines.map((line, index) => (
            <p key={`${index}-${line}`}>{line}</p>
          ))}
        </div>
      ) : null}
      {preview.subtasks.length > 0 ? (
        <ul className="home-draft-subtasks" aria-label="Sub-tasks">
          {preview.subtasks.map((subtask, index) => (
            <li key={`${index}-${subtask}`}>{subtask}</li>
          ))}
          {preview.moreSubtasks > 0 ? <li className="home-draft-more">+{preview.moreSubtasks} more</li> : null}
        </ul>
      ) : null}
      <div className="home-draft-actions">
        <small>Target: connected forge, else local board</small>
        <div className="panel-actions">
          <button type="button" className="btn btn-small" disabled={busy} onClick={onDiscard}>
            Discard
          </button>
          <button type="button" className="btn btn-primary btn-small" disabled={busy} onClick={onCreate}>
            {busy ? 'Creating…' : 'Create task'}
          </button>
        </div>
      </div>
    </section>
  );
}
