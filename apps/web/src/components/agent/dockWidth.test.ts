import { describe, expect, it } from 'vitest';
import {
  DOCK_WIDTH_DEFAULT,
  DOCK_WIDTH_MAX,
  DOCK_WIDTH_MIN,
  clampDockWidth,
  resizedDockWidth,
} from './dockWidth';

describe('agent dock width', () => {
  it('defaults for missing or malformed values', () => {
    expect(clampDockWidth(Number.NaN)).toBe(DOCK_WIDTH_DEFAULT);
    expect(clampDockWidth(Number.POSITIVE_INFINITY)).toBe(DOCK_WIDTH_DEFAULT);
  });

  it('clamps to the supported range', () => {
    expect(clampDockWidth(100)).toBe(DOCK_WIDTH_MIN);
    expect(clampDockWidth(512.6)).toBe(513);
    expect(clampDockWidth(2000)).toBe(DOCK_WIDTH_MAX);
  });

  it('leaves room for the page on narrow viewports', () => {
    expect(clampDockWidth(720, 1000)).toBe(640);
    expect(clampDockWidth(720, 700)).toBe(340);
    expect(clampDockWidth(500, 1200)).toBe(500);
  });

  it('turns a leftward pointer drag into a wider dock', () => {
    expect(resizedDockWidth(410, 60, 1400)).toBe(470);
    expect(resizedDockWidth(410, -60, 1400)).toBe(350);
    expect(resizedDockWidth(410, -500, 1400)).toBe(DOCK_WIDTH_MIN);
  });
});
