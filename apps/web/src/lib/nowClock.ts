/** Slow subscribers (settled cards showing ages) are told every this many 1 s ticks: 30 s. */
export const SLOW_EVERY = 30;

export interface Timers {
  set(callback: () => void, ms: number): number;
  clear(id: number): void;
}

export interface NowClock {
  subscribeFast(listener: () => void): () => void;
  subscribeSlow(listener: () => void): () => void;
  fast(): number;
  slow(): number;
}

/** One interval for every subscriber: it runs only while someone listens. Pure of React and of `window`. */
export function createNowClock(timers: Timers, read: () => number = Date.now): NowClock {
  let now = read();
  let slowNow = now;
  let ticks = 0;
  let timer = 0;
  const fastListeners = new Set<() => void>();
  const slowListeners = new Set<() => void>();
  const size = () => fastListeners.size + slowListeners.size;

  const subscribeTo = (set: Set<() => void>) => (listener: () => void) => {
    if (size() === 0) {
      now = read();
      slowNow = now;
      ticks = 0;
      timer = timers.set(() => {
        now = read();
        ticks += 1;
        fastListeners.forEach((notify) => notify());
        if (ticks % SLOW_EVERY === 0) {
          slowNow = now;
          slowListeners.forEach((notify) => notify());
        }
      }, 1000);
    }
    set.add(listener);
    return () => {
      set.delete(listener);
      if (size() === 0) timers.clear(timer);
    };
  };

  return {
    subscribeFast: subscribeTo(fastListeners),
    subscribeSlow: subscribeTo(slowListeners),
    fast: () => now,
    slow: () => slowNow,
  };
}
