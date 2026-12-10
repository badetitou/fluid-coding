import { ApiRequestError } from '../api/client';

// Pure logic of the inspector window: placement, error classification, section notes, menu movement.
// The window renders what GET /api/inspect says; nothing here computes graph facts.

export interface Point {
  x: number;
  y: number;
}
export interface Size {
  width: number;
  height: number;
}

export const WINDOW_WIDTH = 360;
export const WINDOW_HEIGHT = 400;
export const EDGE_MARGIN = 8;
const ANCHOR_OFFSET = 12;
export const KEY_STEP = 16;

/** The window width: 360 px, or the viewport minus margins on a narrow screen. */
export function windowWidth(viewport: Size): number {
  return Math.max(0, Math.min(WINDOW_WIDTH, viewport.width - 2 * EDGE_MARGIN));
}

/** Keeps a box of `size` fully inside the viewport (minus a margin); a box larger than it sits at the margin. */
export function clampToViewport(at: Point, size: Size, viewport: Size): Point {
  const x = Math.min(at.x, viewport.width - size.width - EDGE_MARGIN);
  const y = Math.min(at.y, viewport.height - size.height - EDGE_MARGIN);
  return { x: Math.max(EDGE_MARGIN, x), y: Math.max(EDGE_MARGIN, y) };
}

/** First position of the window: just right and below the anchor, pulled back inside the viewport. */
export function placeWindow(anchor: Point, viewport: Size): Point {
  const size = { width: windowWidth(viewport), height: Math.min(WINDOW_HEIGHT, viewport.height - 2 * EDGE_MARGIN) };
  return clampToViewport({ x: anchor.x + ANCHOR_OFFSET, y: anchor.y + ANCHOR_OFFSET }, size, viewport);
}

/** Arrow keys on the header move the window; anything else is not a move. */
export function keyMove(key: string, step = KEY_STEP): Point | null {
  switch (key) {
    case 'ArrowLeft': return { x: -step, y: 0 };
    case 'ArrowRight': return { x: step, y: 0 };
    case 'ArrowUp': return { x: 0, y: -step };
    case 'ArrowDown': return { x: 0, y: step };
    default: return null;
  }
}

export function containerPath(container: readonly string[]): string {
  return container.join(' › ');
}

export function fileLine(file: string | undefined, line: number | undefined): string | null {
  if (!file) return null;
  return line === undefined ? file : `${file}:${line}`;
}

// ---------------------------------------------------------------- errors

export type ErrorKind = 'not_found' | 'indexing' | 'failed' | 'invalid' | 'unavailable';

export interface ErrorInfo {
  kind: ErrorKind;
  title: string;
  detail: string;
  /** Asked again on its own (the Model is being built). */
  auto: boolean;
}

/** Maps a failed request to what the window says: the typed refusals of ADR-0067, then the rest. */
export function classifyError(error: unknown): ErrorInfo {
  if (error instanceof ApiRequestError) {
    if (error.code === 'entity_not_found') {
      return { kind: 'not_found', title: 'Entity not found', detail: 'The project Model has no entity with this key. It may have been renamed or removed since the view was drawn.', auto: false };
    }
    if (error.code === 'model_indexing') {
      return { kind: 'indexing', title: 'Model is still being built', detail: 'The answer comes as soon as the project Model is ready. Checking again shortly.', auto: true };
    }
    if (error.code === 'model_failed') {
      return { kind: 'failed', title: 'The Model could not be built', detail: error.message, auto: false };
    }
    return { kind: 'unavailable', title: 'The inspector could not load', detail: error.message, auto: false };
  }
  if (error instanceof Error && error.name === 'ZodError') {
    return { kind: 'invalid', title: 'The answer was not understood', detail: 'The server sent an inspect answer that does not match the contract.', auto: false };
  }
  return { kind: 'unavailable', title: 'The inspector could not load', detail: error instanceof Error ? error.message : String(error), auto: false };
}

/** Automatic checks while the Model is indexing, before the window asks the user to retry. */
export const MAX_AUTO_RETRIES = 6;

/** After the cap the window stops asking on its own and offers "Try again". */
export function giveUp(info: ErrorInfo): ErrorInfo {
  return { ...info, auto: false, detail: 'The Model is still being built after several checks. Try again in a moment.' };
}

/** Section ids are unique per plugin, so the pair (source, id) is the identity of a section. */
export function sectionKey(section: { source: string; id: string }): string {
  return `${section.source}:${section.id}`;
}

/** Escape closes the inspector only when focus is in it or nowhere; another input or panel keeps its Escape. */
export function closesOnEscape(focusInside: boolean, focusOnBody: boolean): boolean {
  return focusInside || focusOnBody;
}

/** Delay before asking again while the Model is indexing: 1 s doubling up to 8 s. */
export function retryDelay(attempt: number): number {
  return Math.min(1000 * 2 ** attempt, 8000);
}

/** `code: message` for a section that did not answer. */
export function problemText(problem: { code: string; message: string } | undefined, state: 'failed' | 'unsupported'): string {
  if (!problem) return state === 'failed' ? 'The plugin failed and gave no reason.' : 'This section does not apply to this entity.';
  return problem.message ? `${problem.code}: ${problem.message}` : problem.code;
}

// ---------------------------------------------------------------- menu

export interface MenuItem {
  id: 'inspect' | 'tag' | 'copy';
  label: string;
  hint?: string;
  /** Why the item cannot be used, shown as its title. */
  disabled?: string;
}

export const MENU_ITEMS: readonly MenuItem[] = [
  { id: 'inspect', label: 'Inspect', hint: 'I' },
  { id: 'tag', label: 'Tag…', disabled: 'Tags arrive with the tagging feature.' },
  { id: 'copy', label: 'Copy entity key' },
];

/** Index of the next enabled item for a menu key, wrapping; `current` is -1 before any focus. */
export function menuTarget(items: readonly MenuItem[], current: number, key: string): number {
  const enabled = items.flatMap((item, index) => (item.disabled ? [] : [index]));
  if (enabled.length === 0) return -1;
  if (key === 'Home') return enabled[0] ?? -1;
  if (key === 'End') return enabled[enabled.length - 1] ?? -1;
  const at = enabled.indexOf(current);
  const step = key === 'ArrowUp' ? -1 : 1;
  const next = at === -1 ? (step === 1 ? 0 : enabled.length - 1) : (at + step + enabled.length) % enabled.length;
  return enabled[next] ?? -1;
}
