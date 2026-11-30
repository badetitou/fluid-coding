import { describe, expect, it } from 'vitest';
import type { AttachmentRef } from '@fluid-coding/contracts';
import {
  MAX_ATTACHMENTS, addAttachment, limitHint, removeAttachment, statusKind, statusLabel,
} from './attachmentModel';

const ref = (n: number): AttachmentRef => ({
  id: `a${n}`, name: `f${n}.pdf`, absolutePath: `/tmp/f${n}.pdf`, mediaType: 'application/pdf', status: 'ready',
});

describe('attachment model', () => {
  it('labels every status and defaults to ready', () => {
    expect(statusLabel('unsupported')).toBe('not supported');
    expect(statusLabel('missing')).toBe('missing');
    expect(statusLabel('unreadable')).toBe('unreadable');
    expect(statusLabel(undefined)).toBe('ready');
    expect(statusKind(undefined)).toBe('ready');
  });

  it('adds without duplicates and stops at the limit', () => {
    expect(addAttachment([ref(1)], ref(1))).toHaveLength(1);
    const full = Array.from({ length: MAX_ATTACHMENTS }, (_, i) => ref(i));
    expect(addAttachment(full, ref(99))).toHaveLength(MAX_ATTACHMENTS);
    expect(addAttachment([ref(1)], ref(2)).map((r) => r.id)).toEqual(['a1', 'a2']);
  });

  it('removes by id and words the limit hint', () => {
    expect(removeAttachment([ref(1), ref(2)], 'a1').map((r) => r.id)).toEqual(['a2']);
    expect(limitHint(0)).toBe('');
    expect(limitHint(2)).toBe('2 of 10 attached');
    expect(limitHint(10)).toContain('Limit');
  });
});
