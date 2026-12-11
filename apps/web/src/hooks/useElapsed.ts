import { elapsedSince, formatElapsed } from '../lib/elapsed';
import { useNow } from './useNow';

/**
 * A live "5m 41s" label that ticks every second (shared tick, no refetch) while `active`. When the run
 * ends (`active` false) the last value stays. Null without a start time.
 */
export function useElapsed(startedAt: string | undefined, active: boolean): string | null {
  const ms = elapsedSince(startedAt, useNow(active));
  return ms === null ? null : formatElapsed(ms);
}
