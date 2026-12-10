import { useCallback, useEffect, useRef, type KeyboardEvent, type MouseEvent, type PointerEvent, type RefObject } from 'react';
import { drawGraph, readPalette, type Scene } from './graphDraw';
import { createEaser, type Easer } from './ease';
import { boxAt, fitRect, nodeAt, toWorld, zoomAt, type View } from './graphModel';

export interface CanvasHandlers {
  onPickNode: (index: number) => void;
  onPickBox: (index: number) => void;
  onHover: (index: number) => void;
  /** Right-click on a node, with the pointer position in client coordinates. */
  onContextNode?: (index: number, at: { x: number; y: number }) => void;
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

  // One ease at a time: any user input, a refit or an unmount cancels the one in flight.
  const easer = useRef<Easer | null>(null);
  if (easer.current === null) {
    easer.current = createEaser(
      { request: (callback) => requestAnimationFrame(callback), cancel: (id) => cancelAnimationFrame(id), now: () => performance.now() },
      (next) => {
        view.current = next;
        draw();
      },
    );
  }
  const stopEase = useCallback(() => easer.current?.cancel(), []);

  const fitAll = useCallback(() => {
    stopEase();
    const { layout } = sceneRef.current;
    view.current = fitRect({ x: 0, y: 0, w: layout.width, h: layout.height }, size.current.width, size.current.height);
    schedule();
  }, [schedule, stopEase]);

  const easeTo = useCallback((target: View) => {
    if (reducedMotion()) {
      stopEase();
      view.current = target;
      schedule();
      return;
    }
    easer.current?.to(view.current, target);
  }, [schedule, stopEase]);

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
      stopEase();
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
      stopEase();
      cancelAnimationFrame(frame.current);
      // A cancelled frame must not block the next `schedule` (React StrictMode mounts effects twice).
      frame.current = 0;
      size.current = { width: 0, height: 0 };
    };
  }, [canvas, fitAll, schedule, stopEase]);

  useEffect(() => {
    schedule();
  }, [scene, schedule]);

  useEffect(() => {
    const box = sceneRef.current.layout.boxes[fit.box];
    if (box && size.current.width > 0) easeTo(fitRect(box, size.current.width, size.current.height, 48, FOCUS_MAX_ZOOM));
    // `seq` re-fires the move when the same cell is chosen twice.
  }, [fit.box, fit.seq, easeTo]);

  const point = (event: { clientX: number; clientY: number; currentTarget: EventTarget }) => {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return toWorld(view.current, event.clientX - rect.left, event.clientY - rect.top);
  };

  return {
    onPointerDown: (event: PointerEvent) => {
      if (event.button !== 0) return;
      stopEase();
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
    onContextMenu: (event: MouseEvent) => {
      const [wx, wy] = point(event);
      const hit = nodeAt(sceneRef.current.layout, wx, wy, HIT_PIXELS / view.current.k);
      if (hit < 0 || !handlers.onContextNode) return;
      event.preventDefault();
      handlers.onContextNode(hit, { x: event.clientX, y: event.clientY });
    },
    onKeyDown: (event: KeyboardEvent) => {
      const pan: Record<string, [number, number]> = { ArrowLeft: [PAN_STEP, 0], ArrowRight: [-PAN_STEP, 0], ArrowUp: [0, PAN_STEP], ArrowDown: [0, -PAN_STEP] };
      if (event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey)) {
        const node = sceneRef.current.selectedNode;
        if (node < 0 || !handlers.onContextNode) return;
        const rect = event.currentTarget.getBoundingClientRect();
        handlers.onContextNode(node, { x: rect.left + 24, y: rect.top + 24 });
        event.preventDefault();
        return;
      }
      const move = pan[event.key];
      if (move || ['+', '=', '-'].includes(event.key)) stopEase();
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
