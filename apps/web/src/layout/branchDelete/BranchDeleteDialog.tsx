import { useEffect } from 'react';
import type { BranchDeleteDialogModel } from './model';

interface BranchDeleteDialogProps {
  model: BranchDeleteDialogModel;
  deleting: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Confirmation before a branch and its worktree are removed. Its lists inform; they do not block. */
export function BranchDeleteDialog({ model, deleting, onConfirm, onCancel }: BranchDeleteDialogProps) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onCancel();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onCancel]);
  return (
    <div className="confirm-backdrop" onClick={onCancel}>
      <div
        className="confirm-dialog branch-delete-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="branch-delete-title"
        aria-describedby="branch-delete-warning"
        onClick={(event) => event.stopPropagation()}
      >
        <h2 id="branch-delete-title">{model.title}</h2>
        <p id="branch-delete-warning">{model.warning}</p>
        {model.lists.map((list) => (
          <div key={list.heading}>
            <p className="project-menu-label">{list.heading}</p>
            <ul className="branch-delete-list">
              {list.items.map((item) => (
                <li key={item}>
                  <code>{item}</code>
                </li>
              ))}
              {list.hidden > 0 ? <li>and {list.hidden} more</li> : null}
            </ul>
          </div>
        ))}
        {model.note ? <p className="settings-note">{model.note}</p> : null}
        <div className="confirm-actions">
          <button type="button" className="btn btn-small" autoFocus onClick={onCancel} disabled={deleting}>
            Cancel
          </button>
          <button type="button" className="btn btn-small btn-danger" onClick={onConfirm} disabled={deleting}>
            {deleting ? 'Deleting…' : model.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
