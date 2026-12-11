/** The control that had focus inside a card: which card, and which of its controls. */
export interface CardFocus {
  key: string;
  slot: string;
}

/**
 * Focus must come back after a card changed column only when the browser dropped it: the control
 * that had it was removed with the old card and nothing else took focus since.
 */
export function shouldRestoreFocus(remembered: { connected: boolean } | null, focusLost: boolean): boolean {
  return remembered !== null && !remembered.connected && focusLost;
}
