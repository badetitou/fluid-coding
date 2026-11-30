/** Pure bounds and math for the Fluid Agent dock width. No DOM or storage access here. */
export const DOCK_WIDTH_MIN = 320;
export const DOCK_WIDTH_DEFAULT = 410;

/** Width of the navigation rail (`--rail` in styles.css); the dock may grow up to it, never past it. */
export const DOCK_RAIL_WIDTH = 36;

/** px always left to the page. */
export const PAGE_MIN = 560;

/** Keyboard step on the divider, in px; Shift uses the larger step. */
export const DOCK_KEY_STEP = 24;
export const DOCK_KEY_STEP_SHIFT = 48;

/**
 * Largest width the dock can take in a viewport: everything except the navigation rail and
 * PAGE_MIN for the page, never below DOCK_WIDTH_MIN.
 */
export function dockWidthLimit(viewportWidth = Number.POSITIVE_INFINITY): number {
  return Math.max(DOCK_WIDTH_MIN, Math.floor(viewportWidth - DOCK_RAIL_WIDTH - PAGE_MIN));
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

/**
 * Width after a key press on the divider of a right-hand dock, or null when the key is not handled.
 * ArrowLeft grows it (the divider moves left), ArrowRight shrinks it, End = maximum, Home = default width.
 */
export function keyboardDockWidth(
  current: number,
  key: string,
  shift: boolean,
  viewportWidth = Number.POSITIVE_INFINITY,
): number | null {
  const step = shift ? DOCK_KEY_STEP_SHIFT : DOCK_KEY_STEP;
  switch (key) {
    case 'ArrowLeft':
      return clampDockWidth(current + step, viewportWidth);
    case 'ArrowRight':
      return clampDockWidth(current - step, viewportWidth);
    case 'End':
      return clampDockWidth(dockWidthLimit(viewportWidth), viewportWidth);
    case 'Home':
      return clampDockWidth(DOCK_WIDTH_DEFAULT, viewportWidth);
    default:
      return null;
  }
}

/** Accessible bounds of the divider for the current viewport. */
export function dockWidthRange(viewportWidth: number): { min: number; max: number } {
  return { min: DOCK_WIDTH_MIN, max: dockWidthLimit(viewportWidth) };
}
