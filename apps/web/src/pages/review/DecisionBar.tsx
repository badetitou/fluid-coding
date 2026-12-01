import { useRef, useState } from 'react';
import type { Task } from '@fluid-coding/contracts';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { canSendComment } from '../../lib/taskComment';
import type { DecisionPlan } from './model';
import { discardConfirmation } from './model';
import { MainDirtyAlert } from './MainDirtyAlert';
import type { useDecision } from './useDecision';

interface DecisionBarProps {
  task: Task;
  plan: DecisionPlan;
  decision: ReturnType<typeof useDecision>;
}

/** Sticky bar at the foot of Review: comment (re-runs the agent), merge or open the pull request, discard the branch. */
export function DecisionBar({ task, plan, decision }: DecisionBarProps) {
  const [writing, setWriting] = useState(false);
  const [text, setText] = useState('');
  const [confirming, setConfirming] = useState(false);
  const discardRef = useRef<HTMLButtonElement>(null);
  const { busy, refusal, notice, dirtyFiles } = decision;
  const working = busy !== null;
  const { integration } = plan;

  return (
    <section className="decision-bar" data-writing={writing} aria-label="Decide this review">
      {writing ? (
        <form
          className="decision-comment"
          onSubmit={(event) => {
            event.preventDefault();
            if (!canSendComment(text)) return;
            void decision.comment(text.trim()).then(() => {
              setText('');
              setWriting(false);
            });
          }}
        >
          <label className="task-detail-subtitle" htmlFor="decision-comment">
            Comment for the agent
          </label>
          <textarea
            id="decision-comment"
            className="task-body-input"
            rows={3}
            autoFocus
            value={text}
            onChange={(event) => setText(event.target.value)}
            placeholder="Ask for a change. The agent runs again in this worktree and the task goes back to In Progress."
          />
          <div className="decision-comment-actions">
            <button type="submit" className="btn btn-primary btn-small" disabled={working || !canSendComment(text)}>
              {busy === 'comment' ? 'Sending…' : 'Send to agent'}
            </button>
            <button type="button" className="btn btn-small" onClick={() => setWriting(false)}>
              Cancel
            </button>
          </div>
        </form>
      ) : null}
      {dirtyFiles ? <MainDirtyAlert files={dirtyFiles} retrying={busy === 'merge'} onRetry={() => void decision.merge(null)} /> : null}
      {refusal ? (
        <p className="settings-error decision-note" role="alert">
          {refusal}
        </p>
      ) : null}
      {notice ? (
        <p className="decision-note decision-ok" role="status">
          {notice}
        </p>
      ) : null}
      <div className="decision-actions">
        {plan.canComment ? (
          <button
            type="button"
            className="btn"
            aria-expanded={writing}
            aria-controls="decision-comment"
            disabled={working}
            onClick={() => setWriting((open) => !open)}
          >
            Comment
          </button>
        ) : null}
        {integration.kind === 'merge' ? (
          <>
            <button
              type="button"
              className="btn btn-primary"
              disabled={working || plan.pending || plan.blocked !== null}
              aria-describedby={plan.blocked ? 'decision-merge-why' : undefined}
              onClick={() => void decision.merge(null)}
            >
              {busy === 'merge' ? 'Merging…' : plan.pending ? 'Reading changes…' : 'Merge into main'}
            </button>
            {plan.blocked ? (
              <span id="decision-merge-why" className="decision-note">
                {plan.blocked}
              </span>
            ) : null}
          </>
        ) : integration.kind === 'open' ? (
          <>
            <button
              type="button"
              className="btn btn-primary"
              disabled={working || plan.pending || plan.blocked !== null}
              aria-describedby={plan.blocked ? 'decision-merge-why' : undefined}
              onClick={() => void decision.openRequest(null)}
            >
              {busy === 'pull-request' ? 'Opening…' : plan.pending ? 'Reading changes…' : 'Open pull request'}
            </button>
            {plan.blocked ? (
              <span id="decision-merge-why" className="decision-note">
                {plan.blocked}
              </span>
            ) : null}
          </>
        ) : integration.url ? (
          <a className="btn btn-primary" href={integration.url} target="_blank" rel="noreferrer">
            Open pull request ↗
          </a>
        ) : (
          <span className="decision-note decision-ok">No pull request is linked yet. Ask the agent to open one.</span>
        )}
        <button ref={discardRef} type="button" className="btn btn-danger decision-discard" disabled={working} onClick={() => setConfirming(true)}>
          {busy === 'discard' ? 'Discarding…' : 'Discard branch'}
        </button>
      </div>
      {confirming ? (
        <ConfirmDialog
          confirmation={discardConfirmation(task)}
          onConfirm={() => {
            setConfirming(false);
            void decision.discard();
          }}
          onCancel={() => {
            setConfirming(false);
            requestAnimationFrame(() => discardRef.current?.focus());
          }}
        />
      ) : null}
    </section>
  );
}
