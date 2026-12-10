import { beforeEach, describe, expect, it, vi } from 'vitest';
import { closeAllInspector, closeEntityMenu, closeInspector, getState, inspect, openEntityMenu, resetInspector, subscribe } from './store';

beforeEach(resetInspector);

describe('inspector store', () => {
  it('opens the window on a key and closes it', () => {
    inspect('rust:a::b', { x: 5, y: 6 });
    expect(getState().target).toMatchObject({ key: 'rust:a::b', anchor: { x: 5, y: 6 } });
    closeInspector();
    expect(getState().target).toBeNull();
  });

  it('closes the menu when Inspect is chosen, and keeps one window', () => {
    openEntityMenu('k1', { x: 1, y: 1 });
    expect(getState().menu?.key).toBe('k1');
    inspect('k1', { x: 1, y: 1 });
    expect(getState().menu).toBeNull();
    inspect('k2', { x: 2, y: 2 });
    expect(getState().target?.key).toBe('k2');
  });

  it('tells subscribers once per change and stops after unsubscribe', () => {
    const listener = vi.fn();
    const off = subscribe(listener);
    openEntityMenu('k', { x: 0, y: 0 });
    closeEntityMenu();
    expect(listener).toHaveBeenCalledTimes(2);
    off();
    inspect('k', { x: 0, y: 0 });
    expect(listener).toHaveBeenCalledTimes(2);
  });

  it('does not notify when there is nothing to close', () => {
    const listener = vi.fn();
    subscribe(listener);
    closeInspector();
    closeEntityMenu();
    expect(listener).not.toHaveBeenCalled();
  });
});

describe('closeAllInspector', () => {
  it('closes the window and the menu together, and is silent when nothing is open', () => {
    const listener = vi.fn();
    subscribe(listener);
    closeAllInspector();
    expect(listener).not.toHaveBeenCalled();
    inspect('k', { x: 0, y: 0 });
    openEntityMenu('k2', { x: 0, y: 0 });
    closeAllInspector();
    expect(getState()).toEqual({ target: null, menu: null });
  });
});
