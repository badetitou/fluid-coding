/** True when an Escape key press should close the dock: not already handled, and focus is inside the dock. */
export function shouldCloseDockOnEscape(key: string, defaultPrevented: boolean, focusInsideDock: boolean): boolean {
  return key === 'Escape' && !defaultPrevented && focusInsideDock;
}
