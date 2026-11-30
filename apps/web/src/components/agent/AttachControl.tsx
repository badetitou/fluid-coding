import { useState, type KeyboardEvent } from 'react';
import type { AttachmentRef } from '@fluid-coding/contracts';
import { AttachmentChips } from './AttachmentChips';
import { canAttach, limitHint } from './attachmentModel';

export interface AttachControlState {
  attachments: readonly AttachmentRef[];
  busy: boolean;
  error: string | null;
}

interface AttachControlProps {
  state: AttachControlState;
  onAttach(path: string): Promise<boolean>;
  onRemove(id: string): void;
}

/** Browsers hide absolute paths, so the user pastes one; the server reads the file by reference. */
export function AttachControl({ state, onAttach, onRemove }: AttachControlProps) {
  const [path, setPath] = useState('');
  const allowed = canAttach(path, state.attachments.length, state.busy);
  const submit = async () => {
    if (allowed && (await onAttach(path))) setPath('');
  };
  // Enter attaches here instead of submitting the chat form.
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void submit();
    }
  };
  const hint = limitHint(state.attachments.length);
  return (
    <div className="attach-control">
      <AttachmentChips attachments={state.attachments} onRemove={onRemove} />
      <div className="attach-row">
        <input className="attach-input" aria-label="Absolute path of a file to attach" placeholder="Attach: paste an absolute file path"
          value={path} spellCheck={false} aria-invalid={state.error ? true : undefined}
          aria-describedby={state.error ? 'attach-error' : undefined}
          onChange={(event) => setPath(event.target.value)} onKeyDown={onKeyDown} />
        <button type="button" className="attach-button" disabled={!allowed} onClick={() => void submit()}>
          {state.busy ? 'Attaching…' : 'Attach'}
        </button>
      </div>
      {state.error ? <small id="attach-error" className="attach-error" role="alert">{state.error}</small> : null}
      {hint && !state.error ? <small className="attach-hint">{hint}</small> : null}
    </div>
  );
}
