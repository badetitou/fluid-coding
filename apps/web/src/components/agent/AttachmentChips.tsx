import type { AttachmentRef } from '@fluid-coding/contracts';
import { statusKind, statusLabel } from './attachmentModel';
import { Icon } from '../Icon';

interface AttachmentChipsProps {
  attachments: readonly AttachmentRef[];
  /** Present in the composer (chips can be removed); absent in the transcript (read-only). */
  onRemove?(id: string): void;
}

/** Filename chips with their status; long names truncate with the full path in the tooltip. */
export function AttachmentChips({ attachments, onRemove }: AttachmentChipsProps) {
  if (attachments.length === 0) return null;
  return (
    <ul className="attachment-chips" aria-label="Attached files">
      {attachments.map((item) => (
        <li key={item.id} className="attachment-chip" data-status={statusKind(item.status)} title={item.absolutePath}>
          <span className="attachment-name">{item.name}</span>
          <small className="attachment-status">{statusLabel(item.status)}</small>
          {onRemove ? (
            <button type="button" className="attachment-remove" aria-label={`Remove ${item.name}`}
              onClick={() => onRemove(item.id)}><Icon name="close" size={12} /></button>
          ) : null}
        </li>
      ))}
    </ul>
  );
}
