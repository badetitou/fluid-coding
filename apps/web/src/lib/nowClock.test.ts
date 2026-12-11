import { describe, expect, it } from 'vitest';
import { createNowClock, SLOW_EVERY } from './nowClock';

function fakeTimers() {
  let callback: (() => void) | null = null;
  let started = 0;
  return {
    timers: {
      set: (fn: () => void) => { callback = fn; started += 1; return 1; },
      clear: () => { callback = null; },
    },
    tick: () => callback?.(),
    running: () => callback !== null,
    started: () => started,
  };
}

describe('createNowClock', () => {
  it('ticks fast listeners every second and slow ones every 30 ticks, on one interval', () => {
    const fake = fakeTimers();
    let time = 0;
    const clock = createNowClock(fake.timers, () => time);
    let fastCalls = 0;
    let slowCalls = 0;
    const offFast = clock.subscribeFast(() => { fastCalls += 1; });
    const offSlow = clock.subscribeSlow(() => { slowCalls += 1; });
    expect(fake.started()).toBe(1);
    for (let i = 1; i < SLOW_EVERY; i += 1) { time += 1000; fake.tick(); }
    expect(fastCalls).toBe(SLOW_EVERY - 1);
    expect(slowCalls).toBe(0);
    expect(clock.slow()).toBe(0);
    time += 1000; fake.tick();
    expect(slowCalls).toBe(1);
    expect(clock.slow()).toBe(time);
    expect(clock.fast()).toBe(time);
    offFast();
    expect(fake.running()).toBe(true);
    offSlow();
    expect(fake.running()).toBe(false);
  });
});
