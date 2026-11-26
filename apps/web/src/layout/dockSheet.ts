/** Pure rules for the Fluid Agent dock on narrow viewports. No DOM access here. */

/** Same breakpoint as the dock sheet media query in styles.css. */
export const NARROW_VIEWPORT_MAX = 900;

export type DockSheet = 'peek' | 'full';

export function isNarrowViewport(viewportWidth: number): boolean {
  return Number.isFinite(viewportWidth) && viewportWidth <= NARROW_VIEWPORT_MAX;
}

/** On a phone the page is the primary surface: start with the dock closed. */
export function initialDockOpen(viewportWidth: number): boolean {
  return !isNarrowViewport(viewportWidth);
}

export function toggledSheet(sheet: DockSheet): DockSheet {
  return sheet === 'peek' ? 'full' : 'peek';
}
