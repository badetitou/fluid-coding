import { useRef } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';
import {
  clampDockWidth,
  dockWidthLimit,
  DOCK_WIDTH_MIN,
  resizedDockWidth,
} from './dockWidth';

interface DockResizerProps {
  width: number;
  onResize(width: number): void;
  onCommit(width: number): void;
  onReset(): void;
}

/** Accessible divider for the right-hand agent panel: drag, arrows or double-click. */
export function DockResizer({
  width,
  onResize,
  onCommit,
  onReset,
}: DockResizerProps) {
  const start = useRef({ x: 0, width });
  const latest = useRef(width);
  const dragging = useRef(false);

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
    const step = event.shiftKey ? 48 : 24;
    if (event.key === 'Home') {
      event.preventDefault();
      onReset();
      return;
    }
    const delta = event.key === 'ArrowLeft' ? -step : event.key === 'ArrowRight' ? step : 0;
    if (!delta) return;
    event.preventDefault();
    const next = clampDockWidth(width + delta, window.innerWidth);
    onResize(next);
    onCommit(next);
  };

  return (
    <div
      className="group absolute inset-y-0 left-0 z-[3] w-2 cursor-col-resize touch-none outline-none max-[900px]:hidden"
      role="separator"
      aria-label="Resize the Fluid Agent panel"
      aria-orientation="vertical"
      aria-valuemin={DOCK_WIDTH_MIN}
      aria-valuemax={dockWidthLimit(window.innerWidth)}
      aria-valuenow={width}
      tabIndex={0}
      title="Drag · arrows · double-click to reset"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    >
      <span aria-hidden="true"
        className="absolute inset-y-0 left-0 w-0.5 bg-transparent transition-colors group-hover:bg-primary group-focus-visible:bg-primary motion-reduce:transition-none" />
    </div>
  );
}
