import { describe, expect, it } from 'vitest';
import {
  DOCK_RAIL_WIDTH,
  DOCK_WIDTH_DEFAULT,
  DOCK_WIDTH_MIN,
  clampDockWidth,
  dockWidthLimit,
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

  it('lets the dock grow up to the navigation rail', () => {
    expect(dockWidthLimit(1400)).toBe(1400 - DOCK_RAIL_WIDTH);
    expect(clampDockWidth(5000, 1400)).toBe(1400 - DOCK_RAIL_WIDTH);
    expect(clampDockWidth(1300, 1400)).toBe(1300);
  });

  it('keeps the minimum width on very narrow viewports', () => {
    expect(dockWidthLimit(200)).toBe(DOCK_WIDTH_MIN);
    expect(clampDockWidth(500, 200)).toBe(DOCK_WIDTH_MIN);
  });

  it('turns a leftward pointer drag into a wider dock', () => {
    expect(resizedDockWidth(410, 60, 1400)).toBe(470);
    expect(resizedDockWidth(410, -60, 1400)).toBe(350);
    expect(resizedDockWidth(410, -500, 1400)).toBe(DOCK_WIDTH_MIN);
    expect(resizedDockWidth(410, 2000, 1400)).toBe(1400 - DOCK_RAIL_WIDTH);
  });
});
