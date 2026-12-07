import { describe, expect, it } from 'vitest';
import { overscanFor } from './model';
import { retryOnFrames } from './retry';

function clock() {
  let queue: (() => void)[] = [];
  return {
    schedule: (run: () => void) => queue.push(run),
    cancel: () => {
      queue = [];
    },
    tick: () => queue.shift()?.(),
    size: () => queue.length,
  };
}

describe('retryOnFrames', () => {
  it('stops at the first success', () => {
    const c = clock();
    let calls = 0;
    retryOnFrames(() => ++calls === 3, 30, c.schedule, c.cancel);
    for (let i = 0; i < 10; i += 1) c.tick();
    expect(calls).toBe(3);
    expect(c.size()).toBe(0);
  });

  it('gives up after the bound', () => {
    const c = clock();
    let calls = 0;
    retryOnFrames(() => ((calls += 1), false), 5, c.schedule, c.cancel);
    for (let i = 0; i < 20; i += 1) c.tick();
    expect(calls).toBe(5);
  });

  it('can be cancelled', () => {
    const c = clock();
    let calls = 0;
    const stop = retryOnFrames(() => ((calls += 1), false), 5, c.schedule, c.cancel);
    stop();
    c.tick();
    expect(calls).toBe(0);
  });
});

describe('overscanFor', () => {
  it('grows with the scroll speed and is capped', () => {
    expect(overscanFor(0, 22)).toBe(12);
    expect(overscanFor(220, 22)).toBeGreaterThan(overscanFor(22, 22));
    expect(overscanFor(1e6, 22)).toBe(160);
  });
});
