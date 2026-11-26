// Per-viewer preference for the Model health card (open or closed). Not repository state.
// Every storage access can throw (private window, blocked site data), so each one is guarded.

export const HEALTH_OPEN_KEY = 'fluid.now.modelHealth.open';

export type HealthStorage = Pick<Storage, 'getItem' | 'setItem'>;

/** The browser's localStorage, or null when it is missing or inaccessible. */
export function defaultStorage(): HealthStorage | null {
  try {
    return typeof window === 'undefined' ? null : window.localStorage;
  } catch (error) {
    console.warn('fluid: localStorage is not accessible', error);
    return null;
  }
}

/** Whether the card was left open. Defaults to closed when nothing is stored or storage fails. */
export function readOpen(storage: HealthStorage | null | undefined): boolean {
  if (!storage) return false;
  try {
    return storage.getItem(HEALTH_OPEN_KEY) === '1';
  } catch (error) {
    console.warn('fluid: could not read the model health preference', error);
    return false;
  }
}

/** Persists the open state. A failed write only loses the preference; the card keeps working. */
export function writeOpen(storage: HealthStorage | null | undefined, open: boolean): void {
  if (!storage) return;
  try {
    storage.setItem(HEALTH_OPEN_KEY, open ? '1' : '0');
  } catch (error) {
    console.warn('fluid: could not save the model health preference', error);
  }
}
