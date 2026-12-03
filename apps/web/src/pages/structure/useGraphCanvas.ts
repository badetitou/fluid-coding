import { useCallback, useEffect, useRef, type KeyboardEvent, type PointerEvent, type RefObject } from 'react';
import { drawGraph, readPalette, type Scene } from './graphDraw';
import { boxAt, fitRect, nodeAt, toWorld, zoomAt, type View } from './graphModel';

export interface CanvasHandlers {
  onPickNode: (index: number) => void;
  onPickBox: (index: number) => void;
  onHover: (index: number) => void;
}

const PAN_STEP = 80;
const HIT_PIXELS = 7;
/** Flying to a small cell stops here, so the neighbours stay in view. */
const FOCUS_MAX_ZOOM = 2.2;

function reducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Pan, zoom, hit-testing and on-demand drawing of the graph canvas. A frame is drawn only when the view,
 * the scene, the size or the theme changes; moving to a cell eases the view unless motion is reduced.
 */
export function useGraphCanvas(canvas: RefObject<HTMLCanvasElement | null>, scene: Scene, fit: { box: number; seq: number }, handlers: CanvasHandlers) {
  const view = useRef<View>({ x: 0, y: 0, k: 1 });
  const sceneRef = useRef(scene);
  const hover = useRef(-1);
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const frame = useRef(0);
  const size = useRef({ width: 0, height: 0 });
  sceneRef.current = scene;

  const draw = useCallback(() => {
    frame.current = 0;
    const element = canvas.current;
    const context = element?.getContext('2d');
    if (!element || !context || size.current.width === 0) return;
    drawGraph(context, size.current.width, size.current.height, window.devicePixelRatio || 1, view.current, { ...sceneRef.current, hoverNode: hover.current }, readPalette(element));
  }, [canvas]);
  const schedule = useCallback(() => {
    if (frame.current === 0) frame.current = requestAnimationFrame(draw);
  }, [draw]);

  const fitAll = useCallback(() => {
    const { layout } = sceneRef.current;
    view.current = fitRect({ x: 0, y: 0, w: layout.width, h: layout.height }, size.current.width, size.current.height);
    schedule();
  }, [schedule]);

  const easeTo = useCallback((target: View) => {
    if (reducedMotion()) {
      view.current = target;
      schedule();
      return;
    }
    const from = view.current;
    const start = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / 240);
      const e = 1 - (1 - t) ** 3;
      view.current = { x: from.x + (target.x - from.x) * e, y: from.y + (target.y - from.y) * e, k: from.k + (target.k - from.k) * e };
      draw();
      if (t < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }, [draw, schedule]);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return undefined;
    const resize = () => {
      const rect = element.getBoundingClientRect();
      const ratio = window.devicePixelRatio || 1;
      const first = size.current.width === 0;
      size.current = { width: rect.width, height: rect.height };
      element.width = Math.round(rect.width * ratio);
      element.height = Math.round(rect.height * ratio);
      if (first) fitAll();
      else schedule();
    };
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const rect = element.getBoundingClientRect();
      view.current = zoomAt(view.current, Math.exp(-event.deltaY * 0.0015), event.clientX - rect.left, event.clientY - rect.top);
      schedule();
    };
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(resize);
    observer?.observe(element);
    const theme = new MutationObserver(schedule);
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    element.addEventListener('wheel', wheel, { passive: false });
    resize();
    return () => {
      observer?.disconnect();
      theme.disconnect();
      element.removeEventListener('wheel', wheel);
      cancelAnimationFrame(frame.current);
      // A cancelled frame must not block the next `schedule` (React StrictMode mounts effects twice).
      frame.current = 0;
      size.current = { width: 0, height: 0 };
    };
  }, [canvas, fitAll, schedule]);

  useEffect(() => {
    schedule();
  }, [scene, schedule]);

  useEffect(() => {
    const box = sceneRef.current.layout.boxes[fit.box];
    if (box && size.current.width > 0) easeTo(fitRect(box, size.current.width, size.current.height, 48, FOCUS_MAX_ZOOM));
    // `seq` re-fires the move when the same cell is chosen twice.
  }, [fit.box, fit.seq, easeTo]);

  const point = (event: PointerEvent) => {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return toWorld(view.current, event.clientX - rect.left, event.clientY - rect.top);
  };

  return {
    onPointerDown: (event: PointerEvent) => {
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
      drag.current = { x: event.clientX, y: event.clientY, moved: false };
    },
    onPointerMove: (event: PointerEvent) => {
      const current = drag.current;
      if (current) {
        const dx = event.clientX - current.x;
        const dy = event.clientY - current.y;
        if (Math.abs(dx) + Math.abs(dy) > 3) current.moved = true;
        view.current = { ...view.current, x: view.current.x + dx, y: view.current.y + dy };
        current.x = event.clientX;
        current.y = event.clientY;
        schedule();
        return;
      }
      const [wx, wy] = point(event);
      const hit = nodeAt(sceneRef.current.layout, wx, wy, HIT_PIXELS / view.current.k);
      if (hit !== hover.current) {
        hover.current = hit;
        handlers.onHover(hit);
        schedule();
      }
    },
    onPointerUp: (event: PointerEvent) => {
      const current = drag.current;
      drag.current = null;
      if (!current || current.moved) return;
      const [wx, wy] = point(event);
      const hit = nodeAt(sceneRef.current.layout, wx, wy, HIT_PIXELS / view.current.k);
      if (hit >= 0) handlers.onPickNode(hit);
      else handlers.onPickBox(boxAt(sceneRef.current.layout, wx, wy));
    },
    onKeyDown: (event: KeyboardEvent) => {
      const pan: Record<string, [number, number]> = { ArrowLeft: [PAN_STEP, 0], ArrowRight: [-PAN_STEP, 0], ArrowUp: [0, PAN_STEP], ArrowDown: [0, -PAN_STEP] };
      const move = pan[event.key];
      const centre = [size.current.width / 2, size.current.height / 2] as const;
      if (move) view.current = { ...view.current, x: view.current.x + move[0], y: view.current.y + move[1] };
      else if (event.key === '+' || event.key === '=') view.current = zoomAt(view.current, 1.3, ...centre);
      else if (event.key === '-') view.current = zoomAt(view.current, 1 / 1.3, ...centre);
      else if (event.key === '0') fitAll();
      else return;
      event.preventDefault();
      schedule();
    },
  };
}
