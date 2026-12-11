/** Pure geometry for the phone chat sheet. No DOM access here. */

export interface VisualViewportBox {
  height: number;
  offsetTop: number;
  /** Pinch-zoom factor; above 1 the box is a magnified window, not the space left by a keyboard. */
  scale?: number;
}

export interface DockFrame {
  top: number;
  height: number;
  /** True when the on-screen keyboard (or similar chrome) covers a real part of the layout viewport. */
  keyboardOpen: boolean;
}

/** Smaller differences are browser chrome (URL bar), not a keyboard. */
const KEYBOARD_MIN_PX = 120;

/**
 * Frame of the full-screen chat on a phone. iOS Safari keeps the layout viewport tall when the keyboard
 * opens, so the sheet follows the visual viewport: it starts at its offset and ends where the keyboard begins.
 * Returns null when the viewport reports nothing usable or is pinch-zoomed; the CSS falls back to 100dvh.
 */
export function dockFrame(viewport: VisualViewportBox | null, layoutHeight: number): DockFrame | null {
  if (!viewport || !Number.isFinite(viewport.height) || viewport.height <= 0) return null;
  if (viewport.scale !== undefined && viewport.scale > 1.01) return null;
  const top = Math.max(0, Number.isFinite(viewport.offsetTop) ? viewport.offsetTop : 0);
  const height = Math.round(viewport.height);
  const covered = layoutHeight - (height + top);
  return { top: Math.round(top), height, keyboardOpen: Number.isFinite(covered) && covered >= KEYBOARD_MIN_PX };
}

/**
 * Elements that must stop receiving focus while a full-screen sheet covers them: at every level between the
 * sheet and the root, all siblings of the branch that holds the sheet.
 */
export interface TreeNode<T> {
  parentElement: T | null;
  children: ArrayLike<T>;
}

export function siblingsOutside<T extends TreeNode<T>>(sheet: T, root: T): T[] {
  const result: T[] = [];
  let node: T = sheet;
  while (node !== root && node.parentElement) {
    const parent: T = node.parentElement;
    for (const child of Array.from(parent.children)) if (child !== node) result.push(child);
    node = parent;
  }
  return result;
}
