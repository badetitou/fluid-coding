import type { View } from './graphModel';

/** The clock the easer runs on; the browser's in the app, a fake one in tests. */
export interface Frames {
  request: (callback: (now: number) => void) => number;
  cancel: (id: number) => void;
  now: () => number;
}

export interface Easer {
  /** Starts easing from `from` to `target`, replacing any ease in flight. */
  to: (from: View, target: View) => void;
  /** Stops the ease where it is. */
  cancel: () => void;
  active: () => boolean;
}

/**
 * One view ease at a time: a new one cancels the pending frame of the previous one, and `cancel`
 * stops it for a user pan or zoom and for unmount, so two eases never fight over the view.
 */
export function createEaser(frames: Frames, apply: (view: View) => void, duration = 240): Easer {
  let pending = 0;
  const cancel = () => {
    if (pending !== 0) frames.cancel(pending);
    pending = 0;
  };
  const to = (from: View, target: View) => {
    cancel();
    const start = frames.now();
    const step = (now: number) => {
      pending = 0;
      const t = Math.min(1, Math.max(0, (now - start) / duration));
      const e = 1 - (1 - t) ** 3;
      apply({ x: from.x + (target.x - from.x) * e, y: from.y + (target.y - from.y) * e, k: from.k + (target.k - from.k) * e });
      if (t < 1) pending = frames.request(step);
    };
    pending = frames.request(step);
  };
  return { to, cancel, active: () => pending !== 0 };
}
