import type { KeyboardEvent, ReactNode, Ref } from 'react';
import { Icon } from '../Icon';

export interface ChatComposerView {
  value: string;
  placeholder: string;
  label: string;
  status: string;
  disabled?: boolean;
  busy?: boolean;
  canSend?: boolean;
  className?: string;
  inputRef?: Ref<HTMLTextAreaElement>;
  /** Id of a nearby element that describes the field (the intent hint). */
  describedBy?: string;
}

export interface ChatComposerActions {
  onChange(value: string): void;
  onSubmit(): void;
  onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>): void;
}

interface ChatComposerProps {
  view: ChatComposerView;
  actions: ChatComposerActions;
  /** Runs controls replace the default status/send row (the dock's mode, provider and model chips). */
  meta?: ReactNode;
  /** Attachment chips and the path field, between the prompt line and the controls. */
  attach?: ReactNode;
}

/** The textarea and send affordance shared by the dock and the Home task chat. */
export function ChatComposer({ view, actions, meta, attach }: ChatComposerProps) {
  return (
    <form className={`agent-composer agent-dock-composer ${view.className ?? ''}`.trim()}
      onSubmit={(event) => { event.preventDefault(); actions.onSubmit(); }}>
      <div className="composer-input">
        <span className="composer-prompt-mark" aria-hidden="true"><Icon name="chevron-right" size={14} /></span>
        <textarea ref={view.inputRef} aria-label={view.label} aria-describedby={view.describedBy} rows={2} value={view.value} disabled={view.disabled}
          placeholder={view.placeholder} onChange={(event) => actions.onChange(event.target.value)}
          onKeyDown={actions.onKeyDown} />
      </div>
      {attach}
      {meta ?? (
        <div className="composer-actions">
          <span className="composer-status">{view.status}</span>
          <button type="submit" className="send-button" disabled={view.disabled || !view.canSend}
            aria-label={view.busy ? 'Sending' : 'Send'} title={`Send · ${view.status}`}>
            {view.busy ? '•••' : '↑'}
          </button>
        </div>
      )}
    </form>
  );
}
