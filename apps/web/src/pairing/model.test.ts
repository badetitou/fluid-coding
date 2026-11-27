import { describe, expect, it } from 'vitest';
import { countdown, deviceRows, qrDataUrl } from './model';

const end = '2026-11-27T10:05:00Z';
const at = (iso: string) => Date.parse(iso);

describe('countdown', () => {
  it('formats minutes and padded seconds', () => {
    expect(countdown(end, at('2026-11-27T10:03:55Z'))).toEqual({ expired: false, seconds: 65, label: '1:05' });
  });
  it('expires at and after the deadline', () => {
    expect(countdown(end, at(end)).expired).toBe(true);
    expect(countdown(end, at('2026-11-27T11:00:00Z')).label).toBe('expired');
  });
  it('treats garbage as expired', () => {
    expect(countdown('nope', 0).expired).toBe(true);
  });
});

describe('deviceRows', () => {
  it('labels blank devices and keeps ids', () => {
    const rows = deviceRows([{ id: 'a', label: '  ', pairedAt: 'bad' }]);
    expect(rows).toEqual([{ id: 'a', label: 'Unknown device', pairedLabel: 'paired at bad' }]);
  });
});

describe('qrDataUrl', () => {
  it('escapes markup', () => {
    expect(qrDataUrl('<svg a="1"></svg>')).not.toContain('<');
  });
});
