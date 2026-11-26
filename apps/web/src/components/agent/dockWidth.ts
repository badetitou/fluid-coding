/** Pure bounds and math for the Fluid Agent dock width. No DOM or storage access here. */
export const DOCK_WIDTH_MIN = 320;
export const DOCK_WIDTH_DEFAULT = 410;
export const DOCK_WIDTH_MAX = 720;

/** Keep at least this much room for the page next to the dock. */
const MIN_CONTENT_WIDTH = 360;

/**
 * Clamps a requested width to the supported range and to the current viewport.
 * An invalid value falls back to the default instead of breaking the shell layout.
 */
export function clampDockWidth(width: number, viewportWidth = Number.POSITIVE_INFINITY): number {
  const requested = Number.isFinite(width) ? Math.round(width) : DOCK_WIDTH_DEFAULT;
  const upper = Math.max(
    DOCK_WIDTH_MIN,
    Math.min(DOCK_WIDTH_MAX, Math.floor(viewportWidth - MIN_CONTENT_WIDTH)),
  );
  return Math.min(Math.max(requested, DOCK_WIDTH_MIN), upper);
}

/** Dragging the divider left grows a right-hand dock, hence the inverted pointer delta. */
export function resizedDockWidth(
  current: number,
  pointerDelta: number,
  viewportWidth = Number.POSITIVE_INFINITY,
): number {
  return clampDockWidth(current + pointerDelta, viewportWidth);
}
