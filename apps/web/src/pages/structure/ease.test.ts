import { describe, expect, it } from 'vitest';
import { createEaser, type Frames } from './ease';

function clock() {
  let time = 0;
  let next = 1;
  const queue = new Map<number, (now: number) => void>();
  const frames: Frames = {
    request: (callback) => {
      const id = next++;
      queue.set(id, callback);
      return id;
    },
    cancel: (id) => void queue.delete(id),
    now: () => time,
  };
  const tick = (ms: number) => {
    time += ms;
    for (const [id, callback] of [...queue]) {
      queue.delete(id);
      callback(time);
    }
  };
  return { frames, tick, pending: () => queue.size };
}

const a = { x: 0, y: 0, k: 1 };
const b = { x: 100, y: 50, k: 3 };
const c = { x: -40, y: 10, k: 2 };

describe('createEaser', () => {
  it('reaches the target and stops asking for frames', () => {
    const { frames, tick, pending } = clock();
    const seen: number[] = [];
    const easer = createEaser(frames, (view) => seen.push(view.x));
    easer.to(a, b);
    tick(120);
    tick(200);
    expect(seen.at(-1)).toBe(100);
    expect(pending()).toBe(0);
    expect(easer.active()).toBe(false);
  });

  it('cancels the previous ease when a new one starts', () => {
    const { frames, tick, pending } = clock();
    const seen: number[] = [];
    const easer = createEaser(frames, (view) => seen.push(view.x));
    easer.to(a, b);
    tick(60);
    easer.to({ x: seen.at(-1) ?? 0, y: 0, k: 1 }, c);
    expect(pending()).toBe(1);
    tick(400);
    expect(seen.at(-1)).toBe(-40);
    expect(seen.every((x) => x <= 100)).toBe(true);
  });

  it('stops where it is on cancel and leaves no frame behind', () => {
    const { frames, tick, pending } = clock();
    const seen: number[] = [];
    const easer = createEaser(frames, (view) => seen.push(view.x));
    easer.to(a, b);
    tick(60);
    const count = seen.length;
    easer.cancel();
    expect(pending()).toBe(0);
    tick(400);
    expect(seen.length).toBe(count);
    expect(easer.active()).toBe(false);
  });
});
