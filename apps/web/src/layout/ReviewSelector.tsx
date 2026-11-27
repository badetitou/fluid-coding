import { useEffect, useRef, useState } from 'react';
import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';
import { reviewApi } from '../api/review';
import { useReloadWorkspace, useWorkspace } from '../app/WorkspaceDataProvider';
import { ReviewOptions } from './ReviewOptions';
import { reviewTrigger } from './reviewModel';

/** Topbar switcher for the branch the views compare: the main checkout, a task worktree or a branch. */
export function ReviewSelector() {
  const workspace = useWorkspace();
  const reloadWorkspace = useReloadWorkspace();
  const menuRef = useRef<HTMLDetailsElement>(null);
  const [state, setState] = useState<ReviewState | null>(null);
  const [busyBranch, setBusyBranch] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    reviewApi.get().then(
      (next) => {
        if (active) setState(next);
      },
      (reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : 'Could not read the review.');
      },
    );
    return () => {
      active = false;
    };
  }, [workspace.generation]);

  if (state === null && error !== null) {
    return (
      <span className="branch-pill review-trigger" role="alert" data-reviewing={false}>
        review unavailable
      </span>
    );
  }
  if (state === null || (state.options.length === 0 && state.active === null)) return null;

  const trigger = reviewTrigger(state, workspace.repo.branch);

  const choose = async (option: ReviewOption) => {
    setBusyBranch(option.branch);
    setError(null);
    try {
      const next = await reviewApi.select(option.kind === 'main' ? null : option.branch);
      setState(next);
      await reloadWorkspace();
      // Close only once the workspace has reloaded, so a failure stays visible in the open menu.
      menuRef.current?.removeAttribute('open');
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not switch the review.');
    } finally {
      setBusyBranch(null);
    }
  };

  return (
    <details ref={menuRef} className="project-switcher review-selector">
      <summary
        className="branch-pill review-trigger"
        data-reviewing={trigger.reviewing}
        aria-label={`Review target, currently ${trigger.label ?? 'no branch'}`}
      >
        <span className="branch-glyph" aria-hidden="true" />
        <span className="review-label">{trigger.label}</span>
        {trigger.reviewing ? <span className="review-badge">review</span> : null}
        <span className="project-chevron" aria-hidden="true" />
      </summary>
      <div className="project-menu review-menu">
        <p className="project-menu-label">Compare a branch</p>
        <ReviewOptions options={state.options} busyBranch={busyBranch} onChoose={(option) => void choose(option)} />
        {error ? <p className="project-menu-error" role="alert">{error}</p> : null}
      </div>
    </details>
  );
}
