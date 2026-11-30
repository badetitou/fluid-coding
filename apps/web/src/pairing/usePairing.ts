import { useCallback, useEffect, useRef, useState } from 'react';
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

  // Only the latest start/stop may write the offer: a slow earlier response must not resurrect a
  // code the server has replaced or a listener the user has stopped.
  const latest = useRef(0);

  const newCode = useCallback(() => {
    const ticket = ++latest.current;
    setLoading(true);
    setError(null);
    pairingApi
      .start()
      .then((next) => {
        if (ticket !== latest.current) return undefined;
        setOffer(next);
        setNow(Date.now());
        return pairingApi.status().then(setStatus);
      })
      .catch((e: unknown) => {
        if (ticket !== latest.current) return;
        setOffer(null);
        setError(message(e));
      })
      .finally(() => {
        if (ticket === latest.current) setLoading(false);
      });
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
    latest.current += 1;
    try {
      setStatus(await pairingApi.stop());
      setOffer(null);
      setLoading(false);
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
