import { describe, expect, it } from 'vitest';
import {
  DOCK_RAIL_WIDTH,
  DOCK_WIDTH_DEFAULT,
  DOCK_WIDTH_MIN,
  PAGE_MIN,
  clampDockWidth,
  dockWidthLimit,
  dockWidthRange,
  keyboardDockWidth,
  resizedDockWidth,
} from './dockWidth';

describe('agent dock width', () => {
  it('defaults for missing or malformed values', () => {
    expect(clampDockWidth(Number.NaN)).toBe(DOCK_WIDTH_DEFAULT);
    expect(clampDockWidth(Number.POSITIVE_INFINITY)).toBe(DOCK_WIDTH_DEFAULT);
  });

  it('clamps to the minimum and rounds', () => {
    expect(clampDockWidth(100)).toBe(DOCK_WIDTH_MIN);
    expect(clampDockWidth(512.6)).toBe(513);
    expect(clampDockWidth(2000)).toBe(2000);
  });

  it('reserves PAGE_MIN for the page', () => {
    expect(dockWidthLimit(1400)).toBe(1400 - DOCK_RAIL_WIDTH - PAGE_MIN);
    expect(dockWidthLimit(1400)).toBe(804);
    expect(clampDockWidth(5000, 1400)).toBe(804);
    expect(clampDockWidth(700, 1400)).toBe(700);
    expect(dockWidthLimit(1280)).toBe(684);
    expect(dockWidthLimit(1000)).toBe(404);
    expect(dockWidthLimit(950)).toBe(354);
    expect(1280 - dockWidthLimit(1280) - DOCK_RAIL_WIDTH).toBeGreaterThanOrEqual(PAGE_MIN);
  });

  it('keeps the minimum width on very narrow viewports', () => {
    expect(dockWidthLimit(200)).toBe(DOCK_WIDTH_MIN);
    expect(dockWidthLimit(900)).toBe(DOCK_WIDTH_MIN);
    expect(clampDockWidth(500, 200)).toBe(DOCK_WIDTH_MIN);
  });

  it('re-clamps a stored width when the window shrinks', () => {
    expect(clampDockWidth(900, 950)).toBe(354);
  });

  it('turns a leftward pointer drag into a wider dock', () => {
    expect(resizedDockWidth(410, 60, 1400)).toBe(470);
    expect(resizedDockWidth(410, -60, 1400)).toBe(350);
    expect(resizedDockWidth(410, -500, 1400)).toBe(DOCK_WIDTH_MIN);
    expect(resizedDockWidth(410, 2000, 1400)).toBe(1400 - DOCK_RAIL_WIDTH - PAGE_MIN);
  });

  it('exposes the divider range for the viewport', () => {
    expect(dockWidthRange(1280)).toEqual({ min: 320, max: 684 });
  });
});

describe('keyboardDockWidth', () => {
  const vw = 1400;
  const current = 410;

  it('grows with ArrowLeft and shrinks with ArrowRight', () => {
    expect(keyboardDockWidth(current, 'ArrowLeft', false, vw)).toBe(434);
    expect(keyboardDockWidth(current, 'ArrowRight', false, vw)).toBe(386);
  });

  it('uses the larger step with Shift', () => {
    expect(keyboardDockWidth(current, 'ArrowLeft', true, vw)).toBe(458);
    expect(keyboardDockWidth(current, 'ArrowRight', true, vw)).toBe(362);
  });

  it('clamps at the bounds', () => {
    expect(keyboardDockWidth(320, 'ArrowRight', false, vw)).toBe(320);
    expect(keyboardDockWidth(800, 'ArrowLeft', false, vw)).toBe(804);
  });

  it('jumps to the widest or default width', () => {
    expect(keyboardDockWidth(current, 'End', false, vw)).toBe(804);
    expect(keyboardDockWidth(current, 'Home', false, vw)).toBe(410);
  });

  it('ignores other keys', () => {
    expect(keyboardDockWidth(current, 'a', false, vw)).toBeNull();
    expect(keyboardDockWidth(current, 'ArrowUp', false, vw)).toBeNull();
  });
});
