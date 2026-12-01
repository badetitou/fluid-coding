import { Link } from 'react-router-dom';
import type { ReviewState } from '@fluid-coding/contracts';
import { echoValue, scopeBar, taskNumber, type ReviewIntent } from '../../layout/reviewScope';

interface ReviewScopeBarProps {
  state: ReviewState | null;
  title: string | null;
  error: string | null;
  missing: ReviewIntent | null;
  leaving: boolean;
  onBack: () => void;
}

/** What the link asked for, in words, when no worktree matches it. */
function missingText(intent: ReviewIntent): string {
  if (intent.kind === 'task') return `Nothing to review for ${echoValue(taskNumber(intent.value))} yet: it has no worktree.`;
  return `No worktree or branch matches ${echoValue(intent.value)}.`;
}

/** The scope the Review tabs read, always visible on the page; Back returns to the main checkout. */
export function ReviewScopeBar({ state, title, error, missing, leaving, onBack }: ReviewScopeBarProps) {
  const bar = state ? scopeBar(state, title) : null;
  return (
    <div className="review-bar" data-reviewing={bar?.reviewing ?? false}>
      <p className="review-bar-text" role="status" aria-live="polite">
        {bar ? (
          <>
            <b className="review-bar-label">{bar.label}</b>
            {bar.detail ? <code className="review-bar-detail">{bar.detail}</code> : null}
          </>
        ) : error ? null : (
          <span className="muted">Reading the review scope…</span>
        )}
      </p>
      {bar?.reviewing ? (
        <button type="button" className="btn btn-small" disabled={leaving} onClick={onBack}>
          {leaving ? 'Leaving…' : 'Back'}
        </button>
      ) : (
        <Link className="btn btn-small" to="/board">
          Pick a task on the Board
        </Link>
      )}
      {missing ? (
        <p className="project-menu-error review-bar-note" role="alert">
          {missingText(missing)}
        </p>
      ) : null}
      {error ? (
        <p className="project-menu-error review-bar-note" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  );
}
