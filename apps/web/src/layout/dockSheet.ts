/** Pure rules for the Fluid Agent dock on narrow viewports. No DOM access here. */

/** Same breakpoint as the dock sheet media query in styles.css. */
const NARROW_VIEWPORT_MAX = 900;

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

/**
 * The chat is a full-screen sheet on a phone held upright (width <= 720 px) and on a short landscape phone
 * (height <= 500 px, width <= 900 px). Keep in sync with the media query in styles/mobile.css.
 */
export const PHONE_SHEET_QUERY = '(max-width: 720px), (max-height: 500px) and (max-width: 900px)';

export function isPhoneSheet(width: number, height: number): boolean {
  return width <= 720 || (height <= 500 && width <= 900);
}
