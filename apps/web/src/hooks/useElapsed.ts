import { useEffect, useState } from 'react';
import { elapsedSince, formatElapsed } from '../lib/elapsed';

/**
 * A live "5m 41s" label that ticks locally every second while `active`, with no refetch. When the run
 * ends (`active` false) the interval is cleared and the last value stays. Null without a start time.
 */
export function useElapsed(startedAt: string | undefined, active: boolean): string | null {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    setNow(Date.now());
    if (!active) return undefined;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [active, startedAt]);
  const ms = elapsedSince(startedAt, now);
  return ms === null ? null : formatElapsed(ms);
}
