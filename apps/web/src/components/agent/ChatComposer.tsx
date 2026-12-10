import type { ClipboardEvent, KeyboardEvent, ReactNode, Ref } from 'react';
import { ChevronRight } from 'lucide-react';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';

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
    <form className={cn('relative mx-3 mb-3 grid gap-1.5 rounded-md border bg-card p-2.5 shadow-sm focus-within:border-primary/70 focus-within:ring-2 focus-within:ring-primary/10', view.className)}
      onSubmit={(event) => { event.preventDefault(); actions.onSubmit(); }}>
      <div className="grid grid-cols-[13px_minmax(0,1fr)] items-start gap-1.5">
        <span className="pt-0.5 text-primary" aria-hidden="true"><ChevronRight className="size-3.5" /></span>
        <Textarea ref={view.inputRef} aria-label={view.label} aria-describedby={view.describedBy} rows={2} value={view.value} disabled={view.disabled}
          className="max-h-40 min-h-12 resize-none border-0 bg-transparent p-0 text-base leading-relaxed shadow-none focus-visible:ring-0 md:text-sm dark:bg-transparent"
          placeholder={view.placeholder} onChange={(event) => actions.onChange(event.target.value)}
          onKeyDown={actions.onKeyDown} onPaste={actions.onPaste} />
      </div>
      {attachments}
      {meta}
    </form>
  );
}
