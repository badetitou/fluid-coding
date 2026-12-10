import { describe, expect, it } from 'vitest';
import type { AttachmentRef } from '@fluid-coding/contracts';
import {
  MAX_ATTACHMENTS, addAttachment, canAttach, cleanPath, clipboardHoldsFile, limitHint, removeAttachment,
  statusKind, statusLabel,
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

  it('trims pasted paths and strips matching quotes', () => {
    expect(cleanPath('  /a/b.png \n')).toBe('/a/b.png');
    expect(cleanPath(' "/a/my file.png" ')).toBe('/a/my file.png');
    expect(cleanPath("'/a/b.png'")).toBe('/a/b.png');
  });

  it('refuses blank input, busy state and the limit', () => {
    expect(canAttach('   ', 0, false)).toBe(false);
    expect(canAttach('/a', 0, true)).toBe(false);
    expect(canAttach('/a', MAX_ATTACHMENTS, false)).toBe(false);
    expect(canAttach('/a', 3, false)).toBe(true);
  });

  it('adds without duplicates and stops at the limit', () => {
    expect(addAttachment([ref(1)], ref(1))).toHaveLength(1);
    const full = Array.from({ length: MAX_ATTACHMENTS }, (_, i) => ref(i));
    expect(addAttachment(full, ref(99))).toHaveLength(MAX_ATTACHMENTS);
    expect(addAttachment([ref(1)], ref(2)).map((r) => r.id)).toEqual(['a1', 'a2']);
  });

  it('sees a file on the clipboard through its type or its entries', () => {
    expect(clipboardHoldsFile({ types: ['Files'], files: { length: 0 } })).toBe(true);
    expect(clipboardHoldsFile({ types: [], files: { length: 1 } })).toBe(true);
    expect(clipboardHoldsFile({ types: ['text/plain', 'text/html'], files: { length: 0 } })).toBe(false);
  });

  it('removes by id and words the limit hint', () => {
    expect(removeAttachment([ref(1), ref(2)], 'a1').map((r) => r.id)).toEqual(['a2']);
    expect(limitHint(0)).toBe('');
    expect(limitHint(2)).toBe('2 of 10 attached');
    expect(limitHint(10)).toContain('Limit');
  });
});
