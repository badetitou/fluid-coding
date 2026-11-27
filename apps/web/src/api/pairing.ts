import { pairingOfferSchema, pairingStatusSchema, type PairingOffer, type PairingStatus } from '@fluid-coding/contracts';
import { apiBase, apiMode, sendJson } from './client';

const idle: PairingStatus = { active: false, address: null, devices: [] };

/** Pairing needs the Rust server (network listener, certificate); mock mode has none. */
export const pairingAvailable = apiMode === 'server';

export class RedeemError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

async function readMessage(response: Response): Promise<string> {
  try {
    const body: unknown = await response.json();
    if (body && typeof body === 'object' && 'error' in body && typeof body.error === 'string') return body.error;
  } catch {
    // Not JSON: fall back to the status line.
  }
  return `${response.status} ${response.statusText}`.trim();
}

const unavailable = () => Promise.reject(new Error('Pairing needs fluid-server; it is not available in demo mode.'));

/** Validated seam for pairing a phone; loopback UI only, the server enforces it. */
export const pairingApi = {
  start(): Promise<PairingOffer> {
    if (apiMode === 'mock') return unavailable();
    return sendJson<unknown>('/pair/start', 'POST', {}).then((v) => pairingOfferSchema.parse(v));
  },

  status(): Promise<PairingStatus> {
    if (apiMode === 'mock') return Promise.resolve(idle);
    return fetch(`${apiBase}/pair/status`, { headers: { accept: 'application/json' } }).then(async (response) => {
      if (!response.ok) throw new Error(await readMessage(response));
      return pairingStatusSchema.parse(await response.json());
    });
  },

  stop(): Promise<PairingStatus> {
    if (apiMode === 'mock') return Promise.resolve(idle);
    return sendJson<unknown>('/pair/stop', 'POST', {}).then((v) => pairingStatusSchema.parse(v));
  },

  revoke(id: string): Promise<PairingStatus> {
    if (apiMode === 'mock') return unavailable();
    return sendJson<unknown>(`/pair/devices/${encodeURIComponent(id)}/revoke`, 'POST', {}).then((v) =>
      pairingStatusSchema.parse(v),
    );
  },

  /** Phone side: exchange the one-time token for a session cookie (204). 401 = used, 410 = expired. */
  async redeem(token: string): Promise<void> {
    if (apiMode === 'mock') return;
    const response = await fetch(`${apiBase}/pair/redeem`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ token }),
    });
    if (!response.ok) throw new RedeemError(response.status, await readMessage(response));
  },
};
