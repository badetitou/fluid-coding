import type { PairedDevice } from '@fluid-coding/contracts';

export interface Countdown {
  expired: boolean;
  /** Whole seconds left, never negative. */
  seconds: number;
  /** `m:ss`, or `expired`. */
  label: string;
}

/** Time left until the one-time token stops working; an unparsable date counts as expired. */
export function countdown(expiresAt: string, now: number): Countdown {
  const end = Date.parse(expiresAt);
  const seconds = Number.isNaN(end) ? 0 : Math.max(0, Math.ceil((end - now) / 1000));
  if (seconds === 0) return { expired: true, seconds: 0, label: 'expired' };
  const pad = String(seconds % 60).padStart(2, '0');
  return { expired: false, seconds, label: `${Math.floor(seconds / 60)}:${pad}` };
}

export interface DeviceRow {
  id: string;
  label: string;
  pairedLabel: string;
}

/** Local `HH:MM`; falls back to the raw string when unparsable. */
export function pairedTime(pairedAt: string): string {
  const date = new Date(pairedAt);
  if (Number.isNaN(date.getTime())) return pairedAt;
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function deviceRows(devices: PairedDevice[]): DeviceRow[] {
  return devices.map((device) => ({
    id: device.id,
    label: device.label.trim() || 'Unknown device',
    pairedLabel: `paired at ${pairedTime(device.pairedAt)}`,
  }));
}

/** The QR as an image source; encoded so no markup from the SVG string ever reaches the DOM tree. */
export function qrDataUrl(qrSvg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(qrSvg)}`;
}
