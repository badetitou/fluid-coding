// The one store of the inspector (ADR-0067 section 4). A view imports `inspect` and `openEntityMenu`
// from here and nothing else; the inspector never imports a view. Plain module state with
// `useSyncExternalStore`, so there is no provider to mount in a view.

export interface Anchor {
  x: number;
  y: number;
}

/** What opened the surface, and the control that gets focus back when it closes. */
export interface Request {
  key: string;
  anchor: Anchor;
  opener: HTMLElement | null;
}

export interface InspectorState {
  /** The entity the window shows; `null` when closed. */
  target: Request | null;
  /** The entity menu; `null` when closed. */
  menu: Request | null;
}

const CLOSED: InspectorState = { target: null, menu: null };
let state: InspectorState = CLOSED;
const listeners = new Set<() => void>();

function set(next: InspectorState): void {
  state = next;
  listeners.forEach((listener) => listener());
}

function opener(): HTMLElement | null {
  return typeof document !== 'undefined' && document.activeElement instanceof HTMLElement ? document.activeElement : null;
}

/** Opens the inspector window on `key`, near `anchor` (client coordinates). Replaces an open window. */
export function inspect(key: string, anchor: Anchor): void {
  // Reopening from the menu keeps the control that had focus before the menu.
  const from = state.menu?.opener ?? state.target?.opener ?? opener();
  set({ target: { key, anchor, opener: from }, menu: null });
}

/** Opens the entity menu (Inspect, Tag, Copy key) at `anchor`. */
export function openEntityMenu(key: string, anchor: Anchor): void {
  set({ ...state, menu: { key, anchor, opener: opener() } });
}

export function closeEntityMenu(): void {
  if (state.menu) set({ ...state, menu: null });
}

export function closeInspector(): void {
  if (state.target) set({ ...state, target: null });
}

/** Closes the window and the menu: a route or project change leaves them pointing at nothing. */
export function closeAllInspector(): void {
  if (state.target || state.menu) set(CLOSED);
}

export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function getState(): InspectorState {
  return state;
}

/** Test helper: back to nothing open. */
export function resetInspector(): void {
  set(CLOSED);
}
