import { useCallback, useEffect, useState } from 'react';
import type { PairingOffer, PairingStatus } from '@fluid-coding/contracts';
import { pairingApi } from '../api/pairing';

export interface PairingState {
  offer: PairingOffer | null;
  status: PairingStatus | null;
  loading: boolean;
  error: string | null;
  now: number;
  newCode: () => void;
  stop: () => Promise<boolean>;
  revoke: (id: string) => void;
}

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Starts pairing when mounted, ticks the clock for the countdown and polls the device list. */
export function usePairing(): PairingState {
  const [offer, setOffer] = useState<PairingOffer | null>(null);
  const [status, setStatus] = useState<PairingStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [now, setNow] = useState(() => Date.now());

  const newCode = useCallback(() => {
    setLoading(true);
    setError(null);
    pairingApi
      .start()
      .then((next) => {
        setOffer(next);
        setNow(Date.now());
        return pairingApi.status().then(setStatus);
      })
      .catch((e: unknown) => {
        setOffer(null);
        setError(message(e));
      })
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    newCode();
  }, [newCode]);

  useEffect(() => {
    if (!offer) return undefined;
    const clock = window.setInterval(() => setNow(Date.now()), 1000);
    const poll = window.setInterval(() => {
      pairingApi.status().then(setStatus).catch(() => undefined);
    }, 3000);
    return () => {
      window.clearInterval(clock);
      window.clearInterval(poll);
    };
  }, [offer]);

  const stop = useCallback(async () => {
    try {
      setStatus(await pairingApi.stop());
      setOffer(null);
      return true;
    } catch (e) {
      setError(message(e));
      return false;
    }
  }, []);

  const revoke = useCallback((id: string) => {
    pairingApi.revoke(id).then(setStatus).catch((e: unknown) => setError(message(e)));
  }, []);

  return { offer, status, loading, error, now, newCode, stop, revoke };
}
