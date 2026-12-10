import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useState, type KeyboardEvent } from 'react';
import type { AttachmentRef } from '@fluid-coding/contracts';
import { pickAttachments, isNativeShell } from '../../lib/nativeShell';
import { Icon } from '../Icon';
import { AttachmentChips } from './AttachmentChips';
import { MAX_ATTACHMENTS, canAttach, limitHint } from './attachmentModel';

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
 * Compact attach action for the composer controls row. The macOS shell opens its own file panel, so
 * files are picked, dropped or pasted as real paths (ADR-0069). A browser cannot read a path, so
 * there the button still reveals a small field where the user pastes one.
 */
export function AttachControl({ state, onAttach }: AttachControlProps) {
  const native = isNativeShell();
  const [open, setOpen] = useState(false);
  const [path, setPath] = useState('');
  const full = state.attachments.length >= MAX_ATTACHMENTS;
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
      {!native && open ? (
        <div className="attach-popover" role="dialog" aria-label="Attach a file">
          <div className="attach-row">
            <Input className="h-8 min-w-0 flex-1" aria-label="Absolute path of a file to attach" placeholder="Paste an absolute file path"
              value={path} spellCheck={false} aria-invalid={state.error ? true : undefined}
              aria-describedby={state.error ? 'attach-error' : undefined}
              onChange={(event) => setPath(event.target.value)} onKeyDown={onKeyDown} autoFocus />
            <Button type="button" size="sm" disabled={!allowed} onClick={() => void submit()}>
              {state.busy ? '…' : 'Add'}
            </Button>
            <Button type="button" variant="outline" size="sm" aria-label="Cancel attach"
              onClick={() => { setOpen(false); setPath(''); }}>Cancel</Button>
          </div>
          {state.error ? <small id="attach-error" className="attach-error" role="alert">{state.error}</small> : null}
          {hint && !state.error ? <small className="attach-hint">{hint}</small> : null}
        </div>
      ) : null}
      {native && state.error ? (
        <div className="attach-popover attach-notice">
          <small id="attach-error" className="attach-error" role="alert">{state.error}</small>
        </div>
      ) : null}
      <button type="button" className="composer-chip composer-chip-attach"
        aria-label={native ? 'Choose files to attach' : 'Attach a file'}
        aria-expanded={native ? undefined : open}
        title={native ? (full ? hint : 'Choose files to attach (or drop and paste them)')
          : 'Attach a file by absolute path'}
        disabled={state.busy || (native && full)}
        onClick={() => { if (native) pickAttachments(); else setOpen((value) => !value); }}>
        <span aria-hidden="true"><Icon name="plus" size={14} /></span> Attach
      </button>
    </div>
  );
}

/** Chips row rendered above the controls, keeping the control row aligned. */
export function AttachChipsRow({ attachments, onRemove }: { attachments: readonly AttachmentRef[]; onRemove(id: string): void }) {
  return <AttachmentChips attachments={attachments} onRemove={onRemove} />;
}
