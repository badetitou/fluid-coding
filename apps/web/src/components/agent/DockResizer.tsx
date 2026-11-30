import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';
import {
  dockWidthLimit,
  DOCK_WIDTH_MIN,
  keyboardDockWidth,
  resizedDockWidth,
} from './dockWidth';

interface DockResizerProps {
  width: number;
  onResize(width: number): void;
  onCommit(width: number): void;
  onReset(): void;
}

/** Accessible divider for the right-hand agent panel: drag, arrows, End/Home or double-click. */
export function DockResizer({
  width,
  onResize,
  onCommit,
  onReset,
}: DockResizerProps) {
  const start = useRef({ x: 0, width });
  const latest = useRef(width);
  const dragging = useRef(false);
  const [max, setMax] = useState(() => dockWidthLimit(window.innerWidth));

  useEffect(() => {
    const onWindowResize = () => setMax(dockWidthLimit(window.innerWidth));
    window.addEventListener('resize', onWindowResize);
    return () => window.removeEventListener('resize', onWindowResize);
  }, []);

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    start.current = { x: event.clientX, width };
    latest.current = width;
    dragging.current = true;
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!dragging.current) return;
    const next = resizedDockWidth(
      start.current.width,
      start.current.x - event.clientX,
      window.innerWidth,
    );
    latest.current = next;
    onResize(next);
  };

  const endDrag = () => {
    if (!dragging.current) return;
    dragging.current = false;
    onCommit(latest.current);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = keyboardDockWidth(width, event.key, event.shiftKey, window.innerWidth);
    if (next === null) return;
    event.preventDefault();
    if (event.key === 'Home') {
      onReset();
      return;
    }
    onResize(next);
    onCommit(next);
  };

  return (
    <div
      className="dock-resizer"
      role="separator"
      aria-label="Resize the Fluid Agent panel"
      aria-orientation="vertical"
      aria-valuemin={DOCK_WIDTH_MIN}
      aria-valuemax={max}
      aria-valuenow={width}
      tabIndex={0}
      title="Drag · arrows · End = widest · Home = reset · double-click to reset"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    />
  );
}
