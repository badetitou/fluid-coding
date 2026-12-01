import { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';
import { reviewApi } from '../api/review';
import { useReloadWorkspace, useWorkspace } from '../app/WorkspaceDataProvider';
import { BranchDeleteDialog } from './branchDelete/BranchDeleteDialog';
import { deleteDialogModel } from './branchDelete/model';
import { useBranchDelete } from './branchDelete/useBranchDelete';
import { ReviewOptions } from './ReviewOptions';
import { menuTrigger } from './reviewScope';

/** Topbar menu "Review a branch": opens Review on a worktree or branch; names the scope while one is set. */
export function ReviewSelector() {
  const workspace = useWorkspace();
  const reloadWorkspace = useReloadWorkspace();
  const navigate = useNavigate();
  const menuRef = useRef<HTMLDetailsElement>(null);
  const [state, setState] = useState<ReviewState | null>(null);
  const [busyBranch, setBusyBranch] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refreshAfterDelete = async () => {
    setState(await reviewApi.get());
    await reloadWorkspace();
    // Close only once the list is current, so a failure stays visible in the open menu.
    menuRef.current?.removeAttribute('open');
  };
  const deletion = useBranchDelete(refreshAfterDelete);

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
        Review unavailable
      </span>
    );
  }
  if (state === null || (state.options.length === 0 && state.active === null)) return null;

  const trigger = menuTrigger(state);
  const shownError = deletion.error ?? error;

  const choose = async (option: ReviewOption) => {
    setBusyBranch(option.branch);
    setError(null);
    try {
      const next = await reviewApi.select(option.kind === 'main' ? null : option.branch);
      setState(next);
      await reloadWorkspace();
      // Close only once the workspace has reloaded, so a failure stays visible in the open menu.
      menuRef.current?.removeAttribute('open');
      if (option.kind !== 'main') navigate('/review/changes');
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not switch the review.');
    } finally {
      setBusyBranch(null);
    }
  };

  return (
    <>
      <details ref={menuRef} className="project-switcher review-selector">
        <summary
          className="branch-pill review-trigger"
          data-reviewing={trigger.reviewing}
          aria-label={trigger.reviewing ? `${trigger.label}. Open the menu to review another branch` : trigger.label}
        >
          <span className="review-label">{trigger.label}</span>
          <span className="project-chevron" aria-hidden="true" />
        </summary>
        <div className="project-menu review-menu">
          <p className="project-menu-label">Review a branch</p>
          <ReviewOptions
            options={state.options}
            busyBranch={busyBranch}
            deleting={deletion.deleting}
            onChoose={(option) => void choose(option)}
            onDelete={(option) => deletion.request(option.branch)}
          />
          {shownError ? <p className="project-menu-error" role="alert">{shownError}</p> : null}
        </div>
      </details>
      {deletion.pending ? (
        <BranchDeleteDialog
          model={deleteDialogModel(
            deletion.pending.branch,
            deletion.pending.preview,
            deletion.pending.previewError,
          )}
          deleting={deletion.deleting !== null}
          onConfirm={deletion.confirm}
          onCancel={deletion.cancel}
        />
      ) : null}
    </>
  );
}
