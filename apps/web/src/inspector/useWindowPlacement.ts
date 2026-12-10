import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type RefObject } from 'react';
import { clampToViewport, keyMove, placeWindow, type Point } from './model';
import type { Anchor } from './store';

const viewport = () => ({ width: window.innerWidth, height: window.innerHeight });

/** Position of the floating window: starts by the anchor, moves by pointer drag or arrow keys on the header. */
export function useWindowPlacement(anchor: Anchor, box: RefObject<HTMLElement | null>) {
  const [at, setAt] = useState<Point>(() => placeWindow(anchor, viewport()));
  const drag = useRef<{ dx: number; dy: number } | null>(null);

  const moveTo = useCallback((next: Point) => {
    const rect = box.current?.getBoundingClientRect();
    const size = { width: rect?.width ?? 0, height: rect?.height ?? 0 };
    setAt(clampToViewport(next, size, viewport()));
  }, [box]);

  // A resized viewport pulls the window back inside.
  useEffect(() => {
    const onResize = () => setAt((current) => clampToViewport(current, { width: box.current?.offsetWidth ?? 0, height: box.current?.offsetHeight ?? 0 }, viewport()));
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, [box]);

  const handle = {
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (event.button !== 0 || (event.target as HTMLElement).closest('button')) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      drag.current = { dx: event.clientX - at.x, dy: event.clientY - at.y };
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      const from = drag.current;
      if (from) moveTo({ x: event.clientX - from.dx, y: event.clientY - from.dy });
    },
    onPointerUp: () => {
      drag.current = null;
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      const step = keyMove(event.key);
      if (!step || event.target !== event.currentTarget) return;
      event.preventDefault();
      moveTo({ x: at.x + step.x, y: at.y + step.y });
    },
  };
  return { at, handle };
}
