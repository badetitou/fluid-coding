import type { ClipboardEvent, KeyboardEvent, ReactNode, Ref } from 'react';
import { Icon } from '../Icon';

export interface ChatComposerView {
  value: string;
  placeholder: string;
  label: string;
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
  /** A paste in the prompt line; a file on the clipboard becomes an attachment (ADR-0069). */
  onPaste?(event: ClipboardEvent<HTMLTextAreaElement>): void;
}

interface ChatComposerProps {
  view: ChatComposerView;
  actions: ChatComposerActions;
  /** The controls row: agent chips, settings and send. */
  meta: ReactNode;
  /** Attachment chips shown between the prompt line and the controls. */
  attachments?: ReactNode;
}

/** The textarea and send affordance shared by the dock and the Home task chat. */
export function ChatComposer({ view, actions, meta, attachments }: ChatComposerProps) {
  return (
    <form className={`agent-composer agent-dock-composer ${view.className ?? ''}`.trim()}
      onSubmit={(event) => { event.preventDefault(); actions.onSubmit(); }}>
      <div className="composer-input">
        <span className="composer-prompt-mark" aria-hidden="true"><Icon name="chevron-right" size={14} /></span>
        <textarea ref={view.inputRef} aria-label={view.label} aria-describedby={view.describedBy} rows={2} value={view.value} disabled={view.disabled}
          placeholder={view.placeholder} onChange={(event) => actions.onChange(event.target.value)}
          onKeyDown={actions.onKeyDown} onPaste={actions.onPaste} />
      </div>
      {attachments}
      {meta}
    </form>
  );
}
