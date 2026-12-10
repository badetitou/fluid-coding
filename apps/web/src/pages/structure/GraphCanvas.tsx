import { useRef } from 'react';
import type { Scene } from './graphDraw';
import { useGraphCanvas, type CanvasHandlers } from './useGraphCanvas';

interface CanvasProps extends CanvasHandlers {
  scene: Scene;
  /** Box to bring into view; `seq` repeats the move when the same box is chosen again. */
  fit: { box: number; seq: number };
}

/** The 2D canvas of the graph. Drag pans, wheel zooms; with focus, arrows pan, + and - zoom, 0 fits all. */
export function GraphCanvas({ scene, fit, onPickNode, onPickBox, onHover, onContextNode }: CanvasProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const handlers = useGraphCanvas(canvas, scene, fit, { onPickNode, onPickBox, onHover, onContextNode });
  return (
    <canvas
      ref={canvas}
      className="graph-canvas"
      tabIndex={0}
      role="img"
      aria-label={`Graph of ${scene.layout.px.length} entities in ${scene.layout.boxes.length} cells. Use the cell list to move between cells; arrows pan, plus and minus zoom, zero fits all.`}
      {...handlers}
    />
  );
}
