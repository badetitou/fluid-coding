import type { AttachmentRef, AttachmentStatus } from '@fluid-coding/contracts';

/** The server refuses more than this many attachments on one message (ADR-0049). */
export const MAX_ATTACHMENTS = 10;

const STATUS_LABELS: Record<AttachmentStatus, string> = {
  ready: 'ready',
  unsupported: 'not supported',
  missing: 'missing',
  unreadable: 'unreadable',
};

/** A ref without a status was saved before statuses existed; it reads as ready. */
export function statusLabel(status: AttachmentStatus | undefined): string {
  return STATUS_LABELS[status ?? 'ready'];
}

export function statusKind(status: AttachmentStatus | undefined): AttachmentStatus {
  return status ?? 'ready';
}

/** Adds a ref; the same file attached twice keeps its first chip, and the limit holds. */
export function addAttachment(list: readonly AttachmentRef[], ref: AttachmentRef): AttachmentRef[] {
  if (list.length >= MAX_ATTACHMENTS) return [...list];
  if (list.some((item) => item.id === ref.id || item.absolutePath === ref.absolutePath)) return [...list];
  return [...list, ref];
}

export function removeAttachment(list: readonly AttachmentRef[], id: string): AttachmentRef[] {
  return list.filter((item) => item.id !== id);
}

/** Limit hint under the field: empty until the user is near or at the limit. */
export function limitHint(count: number): string {
  if (count >= MAX_ATTACHMENTS) return `Limit of ${MAX_ATTACHMENTS} attachments reached.`;
  return count > 0 ? `${count} of ${MAX_ATTACHMENTS} attached` : '';
}
