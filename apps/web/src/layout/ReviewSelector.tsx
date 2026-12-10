import { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';
import { reviewApi } from '../api/review';
import { useReloadWorkspace, useWorkspace } from '../app/WorkspaceDataProvider';
import { BranchDeleteDialog } from './branchDelete/BranchDeleteDialog';
import { deleteDialogModel } from './branchDelete/model';
import { useBranchDelete } from './branchDelete/useBranchDelete';
import { ReviewOptions } from './ReviewOptions';
import { ReviewMenu } from './ReviewMenu';
import { menuTrigger } from './reviewScope';

/** Topbar menu "Review a branch": opens Review on a worktree or branch; names the scope while one is set. */
export function ReviewSelector() {
  const workspace = useWorkspace();
  const reloadWorkspace = useReloadWorkspace();
  const navigate = useNavigate();
  const closeMenu = useRef<(() => void) | null>(null);
  const [state, setState] = useState<ReviewState | null>(null);
  const [busyBranch, setBusyBranch] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refreshAfterDelete = async () => {
    setState(await reviewApi.get());
    await reloadWorkspace();
    // Close only once the list is current, so a failure stays visible in the open menu.
    closeMenu.current?.();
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
      <span
        className="inline-flex h-6 items-center rounded-full border bg-card px-2.5 font-mono text-sm text-destructive"
        role="alert"
        data-reviewing={false}
      >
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
      closeMenu.current?.();
      if (option.kind !== 'main') navigate('/review/changes');
    } catch (reason: unknown) {
      setError(reason instanceof Error ? reason.message : 'Could not switch the review.');
    } finally {
      setBusyBranch(null);
    }
  };

  return (
    <ReviewMenu trigger={trigger} closeRef={closeMenu}>
      <ReviewOptions
        options={state.options}
        busyBranch={busyBranch}
        deleting={deletion.deleting}
        onChoose={(option) => void choose(option)}
        onDelete={(option) => deletion.request(option.branch)}
      />
      {shownError ? <p className="m-0 p-2.5 text-sm text-destructive" role="alert">{shownError}</p> : null}
      {/* Rendered inside the menu's React tree: the popover stays open behind the dialog, so a failure shows there. */}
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
    </ReviewMenu>
  );
}
