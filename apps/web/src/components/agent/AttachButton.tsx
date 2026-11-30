import { MAX_ATTACHMENTS } from './attachmentModel';

interface AttachButtonProps {
  count: number;
  busy: boolean;
  onPick(): void;
}

/** Paperclip beside Send: opens the operating system's file picker (ADR-0052). */
export function AttachButton({ count, busy, onPick }: AttachButtonProps) {
  const full = count >= MAX_ATTACHMENTS;
  return (
    <button type="button" className="composer-icon attach-button" aria-label="Attach a file"
      title={full ? `Limit of ${MAX_ATTACHMENTS} attachments reached` : 'Attach a file from your computer'}
      disabled={busy || full} onClick={onPick}>
      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2"
        strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false">
        <path d="M21.44 11.05l-9.19 9.19a6 6 0 0 1-8.49-8.49l9.19-9.19a4 4 0 0 1 5.66 5.66l-9.2 9.19a2 2 0 0 1-2.83-2.83l8.49-8.48" />
      </svg>
    </button>
  );
}
