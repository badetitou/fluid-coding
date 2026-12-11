import { useRef, useSyncExternalStore } from 'react';

// One interval for every subscriber: cards, timers and step ages share the same 1 s tick.
let now = Date.now();
let timer: number | undefined;
const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  if (listeners.size === 0) {
    now = Date.now();
    timer = window.setInterval(() => {
      now = Date.now();
      listeners.forEach((notify) => notify());
    }, 1000);
  }
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) window.clearInterval(timer);
  };
}

const idle = () => () => undefined;
const snapshot = () => now;

/** The current time in ms, ticking every second while `active` (shared tick); frozen at mount otherwise. */
export function useNow(active: boolean): number {
  const frozen = useRef(Date.now());
  const live = useSyncExternalStore(active ? subscribe : idle, snapshot, snapshot);
  return active ? live : frozen.current;
}
