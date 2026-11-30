import type { AttachmentRef } from '@fluid-coding/contracts';
import { AttachmentChips } from './AttachmentChips';
import { limitHint } from './attachmentModel';

interface AttachmentTrayProps {
  attachments: readonly AttachmentRef[];
  error: string | null;
  onRemove(id: string): void;
}

/** Chips of the files this message will carry, with a failed pick's error under them. */
export function AttachmentTray({ attachments, error, onRemove }: AttachmentTrayProps) {
  if (attachments.length === 0 && !error) return null;
  const hint = limitHint(attachments.length);
  return (
    <div className="attach-tray">
      <AttachmentChips attachments={attachments} onRemove={onRemove} />
      {error ? <small className="attach-error" role="alert">{error}</small> : null}
      {hint && !error ? <small className="attach-hint">{hint}</small> : null}
    </div>
  );
}
