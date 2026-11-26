import { useEffect } from 'react';
import type { DeleteConfirmation } from '../lib/taskDelete';

interface ConfirmDialogProps {
  confirmation: DeleteConfirmation;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({ confirmation, onConfirm, onCancel }: ConfirmDialogProps) {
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
        className="confirm-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        aria-describedby="confirm-message"
        onClick={(event) => event.stopPropagation()}
      >
        <h2 id="confirm-title">{confirmation.title}</h2>
        <p id="confirm-message">{confirmation.message}</p>
        <div className="confirm-actions">
          <button type="button" className="btn btn-small" autoFocus onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="btn btn-small btn-danger" onClick={onConfirm}>
            {confirmation.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
