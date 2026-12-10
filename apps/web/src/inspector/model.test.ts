import { describe, expect, it } from 'vitest';
import { ApiRequestError } from '../api/client';
import {
  EDGE_MARGIN, MAX_AUTO_RETRIES, MENU_ITEMS, closesOnEscape, giveUp, sectionKey, classifyError, clampToViewport, containerPath, fileLine, keyMove, menuTarget, placeWindow, problemText, retryDelay, windowWidth,
} from './model';

const screen = { width: 1000, height: 700 };

describe('placement', () => {
  it('puts the window just right and below the anchor', () => {
    expect(placeWindow({ x: 100, y: 100 }, screen)).toEqual({ x: 112, y: 112 });
  });

  it('pulls a window anchored near the bottom right back inside the viewport', () => {
    const at = placeWindow({ x: 990, y: 690 }, screen);
    expect(at.x + 360).toBeLessThanOrEqual(1000 - EDGE_MARGIN);
    expect(at.y + 400).toBeLessThanOrEqual(700 - EDGE_MARGIN);
  });

  it('narrows to the viewport at 375 px and sits at the left margin', () => {
    const narrow = { width: 375, height: 667 };
    expect(windowWidth(narrow)).toBe(359);
    expect(placeWindow({ x: 300, y: 50 }, narrow).x).toBe(EDGE_MARGIN);
  });

  it('never leaves the top left corner while dragged', () => {
    expect(clampToViewport({ x: -50, y: -9 }, { width: 360, height: 200 }, screen)).toEqual({ x: EDGE_MARGIN, y: EDGE_MARGIN });
  });

  it('moves by arrow keys only', () => {
    expect(keyMove('ArrowLeft')).toEqual({ x: -16, y: 0 });
    expect(keyMove('ArrowDown', 4)).toEqual({ x: 0, y: 4 });
    expect(keyMove('Enter')).toBeNull();
  });
});

describe('header text', () => {
  it('joins the container path and the file position', () => {
    expect(containerPath(['fluid_core', 'sessions'])).toBe('fluid_core › sessions');
    expect(containerPath([])).toBe('');
    expect(fileLine('a.rs', 42)).toBe('a.rs:42');
    expect(fileLine('a.rs', undefined)).toBe('a.rs');
    expect(fileLine(undefined, 3)).toBeNull();
  });
});

describe('classifyError', () => {
  it('names the three typed refusals', () => {
    expect(classifyError(new ApiRequestError('x', 'entity_not_found')).kind).toBe('not_found');
    const indexing = classifyError(new ApiRequestError('x', 'model_indexing'));
    expect(indexing).toMatchObject({ kind: 'indexing', title: 'Model is still being built', auto: true });
    const failed = classifyError(new ApiRequestError('/inspect failed: the Model broke', 'model_failed'));
    expect(failed).toMatchObject({ kind: 'failed', auto: false });
    expect(failed.detail).toContain('the Model broke');
  });

  it('treats a contract violation and a network error apart', () => {
    const zod = Object.assign(new Error('bad'), { name: 'ZodError' });
    expect(classifyError(zod).kind).toBe('invalid');
    expect(classifyError(new TypeError('Failed to fetch'))).toMatchObject({ kind: 'unavailable', detail: 'Failed to fetch' });
    expect(classifyError('boom').detail).toBe('boom');
  });

  it('backs off while indexing, capped', () => {
    expect([0, 1, 2, 3, 9].map(retryDelay)).toEqual([1000, 2000, 4000, 8000, 8000]);
  });
});

describe('problemText', () => {
  it('shows code and message, or a fallback per state', () => {
    expect(problemText({ code: 'timeout', message: 'slow' }, 'failed')).toBe('timeout: slow');
    expect(problemText({ code: 'not_placed', message: '' }, 'unsupported')).toBe('not_placed');
    expect(problemText(undefined, 'failed')).toContain('no reason');
    expect(problemText(undefined, 'unsupported')).toContain('does not apply');
  });
});

describe('menu', () => {
  it('offers Inspect, a disabled Tag with a reason, and Copy key', () => {
    expect(MENU_ITEMS.map((item) => item.id)).toEqual(['inspect', 'tag', 'copy']);
    expect(MENU_ITEMS[1]?.disabled).toMatch(/tagging feature/);
  });

  it('moves between enabled items only, wrapping', () => {
    expect(menuTarget(MENU_ITEMS, 0, 'ArrowDown')).toBe(2);
    expect(menuTarget(MENU_ITEMS, 2, 'ArrowDown')).toBe(0);
    expect(menuTarget(MENU_ITEMS, 0, 'ArrowUp')).toBe(2);
    expect(menuTarget(MENU_ITEMS, 1, 'ArrowDown')).toBe(0);
    expect(menuTarget(MENU_ITEMS, 2, 'Home')).toBe(0);
    expect(menuTarget(MENU_ITEMS, 0, 'End')).toBe(2);
  });
});

describe('section identity', () => {
  it('is the pair source and id, so equal ids of two plugins do not collide', () => {
    expect(sectionKey({ source: 'model', id: 'edges' })).toBe('model:edges');
    expect(sectionKey({ source: 'a', id: 'x' })).not.toBe(sectionKey({ source: 'b', id: 'x' }));
  });
});

describe('Escape scope', () => {
  it('closes from inside the window or with nothing focused, never from another control', () => {
    expect(closesOnEscape(true, false)).toBe(true);
    expect(closesOnEscape(false, true)).toBe(true);
    expect(closesOnEscape(false, false)).toBe(false);
  });
});

describe('indexing retries', () => {
  it('caps the automatic checks and then asks the user', () => {
    expect(MAX_AUTO_RETRIES).toBe(6);
    const indexing = classifyError(new ApiRequestError('x', 'model_indexing'));
    const done = giveUp(indexing);
    expect(done.auto).toBe(false);
    expect(done.kind).toBe('indexing');
    expect(done.detail).toContain('Try again');
  });
});
