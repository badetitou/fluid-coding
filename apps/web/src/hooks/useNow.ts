import { useRef, useSyncExternalStore } from 'react';
import { createNowClock } from '../lib/nowClock';

const clock = createNowClock({
  set: (callback, ms) => window.setInterval(callback, ms),
  clear: (id) => window.clearInterval(id),
});
const never = () => () => undefined;

/**
 * The current time in ms: every second while `active` (shared tick). When not active it follows a
 * slow tick (30 s) if `ageWhenIdle` (a settled card's step ages), else it stays at the mount time.
 */
export function useNow(active: boolean, ageWhenIdle = false): number {
  const mounted = useRef(Date.now());
  const subscribe = active ? clock.subscribeFast : ageWhenIdle ? clock.subscribeSlow : never;
  const read = active ? clock.fast : ageWhenIdle ? clock.slow : () => mounted.current;
  return useSyncExternalStore(subscribe, read, read);
}
