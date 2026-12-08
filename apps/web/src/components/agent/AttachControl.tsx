import { useState, type KeyboardEvent } from 'react';
import type { AttachmentRef } from '@fluid-coding/contracts';
import { AttachmentChips } from './AttachmentChips';
import { canAttach, limitHint } from './attachmentModel';
import { Icon } from '../Icon';

interface AttachControlState {
  attachments: readonly AttachmentRef[];
  busy: boolean;
  error: string | null;
}

interface AttachControlProps {
  state: AttachControlState;
  onAttach(path: string): Promise<boolean>;
}

/**
 * Compact attach action for the composer controls row. Browsers hide absolute paths, so the user
 * pastes one into the small inline field; the server reads the file by reference.
 */
export function AttachControl({ state, onAttach }: AttachControlProps) {
  const [open, setOpen] = useState(false);
  const [path, setPath] = useState('');
  const allowed = canAttach(path, state.attachments.length, state.busy);
  const submit = async () => {
    if (allowed && (await onAttach(path))) {
      setPath('');
      setOpen(false);
    }
  };
  // Enter attaches here instead of submitting the chat form.
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      setOpen(false);
      return;
    }
    if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void submit();
    }
  };
  const hint = limitHint(state.attachments.length);
  return (
    <div className="attach-control">
      {open ? (
        <div className="attach-popover" role="dialog" aria-label="Attach a file">
          <div className="attach-row">
            <input className="attach-input" aria-label="Absolute path of a file to attach" placeholder="Paste an absolute file path"
              value={path} spellCheck={false} aria-invalid={state.error ? true : undefined}
              aria-describedby={state.error ? 'attach-error' : undefined}
              onChange={(event) => setPath(event.target.value)} onKeyDown={onKeyDown} autoFocus />
            <button type="button" className="attach-button" disabled={!allowed} onClick={() => void submit()}>
              {state.busy ? '…' : 'Add'}
            </button>
            <button type="button" className="attach-button attach-cancel" aria-label="Cancel attach"
              onClick={() => { setOpen(false); setPath(''); }}>Cancel</button>
          </div>
          {state.error ? <small id="attach-error" className="attach-error" role="alert">{state.error}</small> : null}
          {hint && !state.error ? <small className="attach-hint">{hint}</small> : null}
        </div>
      ) : null}
      <button type="button" className="composer-chip composer-chip-attach" aria-label="Attach a file"
        aria-expanded={open} title="Attach a file by absolute path" disabled={state.busy}
        onClick={() => setOpen((value) => !value)}>
        <span aria-hidden="true"><Icon name="plus" size={14} /></span> Attach
      </button>
    </div>
  );
}

/** Chips row rendered above the controls, keeping the control row aligned. */
export function AttachChipsRow({ attachments, onRemove }: { attachments: readonly AttachmentRef[]; onRemove(id: string): void }) {
  return <AttachmentChips attachments={attachments} onRemove={onRemove} />;
}
