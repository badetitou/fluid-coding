/** Pure bounds and math for the Fluid Agent dock width. No DOM or storage access here. */
export const DOCK_WIDTH_MIN = 320;
export const DOCK_WIDTH_DEFAULT = 410;

/** Width of the navigation rail (`--rail` in styles.css); the dock may grow up to it, never past it. */
export const DOCK_RAIL_WIDTH = 36;

/** Largest width the dock can take in a viewport: everything except the navigation rail. */
export function dockWidthLimit(viewportWidth = Number.POSITIVE_INFINITY): number {
  return Math.max(DOCK_WIDTH_MIN, Math.floor(viewportWidth - DOCK_RAIL_WIDTH));
}

/**
 * Clamps a requested width to the supported range and to the current viewport.
 * An invalid value falls back to the default instead of breaking the shell layout.
 */
export function clampDockWidth(width: number, viewportWidth = Number.POSITIVE_INFINITY): number {
  const requested = Number.isFinite(width) ? Math.round(width) : DOCK_WIDTH_DEFAULT;
  return Math.min(Math.max(requested, DOCK_WIDTH_MIN), dockWidthLimit(viewportWidth));
}

/** Dragging the divider left grows a right-hand dock, hence the inverted pointer delta. */
export function resizedDockWidth(
  current: number,
  pointerDelta: number,
  viewportWidth = Number.POSITIVE_INFINITY,
): number {
  return clampDockWidth(current + pointerDelta, viewportWidth);
}
