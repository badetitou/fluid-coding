import { useCallback, useEffect, useState } from 'react';
import { clampDockWidth, DOCK_WIDTH_DEFAULT } from './dockWidth';

const STORAGE_KEY = 'fluid:agent-dock-width';

export interface DockWidthController {
  width: number;
  /** Preview a width while dragging; it is not remembered until commit. */
  resize(width: number): void;
  /** Apply and remember a width after a drag or a keyboard adjustment. */
  commit(width: number): void;
  reset(): void;
}

function readStoredWidth(): number {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    return raw === null
      ? DOCK_WIDTH_DEFAULT
      : clampDockWidth(Number(raw), window.innerWidth);
  } catch (cause) {
    console.warn('Could not read the agent dock width; using the default.', cause);
    return DOCK_WIDTH_DEFAULT;
  }
}

/** Browser-local shell preference: the shared settings contract stays unchanged. */
export function useDockWidth(): DockWidthController {
  const [width, setWidth] = useState(DOCK_WIDTH_DEFAULT);

  useEffect(() => {
    setWidth(readStoredWidth());
  }, []);

  // Re-clamp the displayed width to the window; the stored preference is not overwritten.
  useEffect(() => {
    const onWindowResize = () => setWidth((current) => clampDockWidth(current, window.innerWidth));
    window.addEventListener('resize', onWindowResize);
    return () => window.removeEventListener('resize', onWindowResize);
  }, []);

  const resize = useCallback((next: number) => {
    setWidth(clampDockWidth(next, window.innerWidth));
  }, []);

  const commit = useCallback((next: number) => {
    const value = clampDockWidth(next, window.innerWidth);
    setWidth(value);
    try {
      window.localStorage.setItem(STORAGE_KEY, String(value));
    } catch (cause) {
      console.warn('Could not remember the agent dock width.', cause);
    }
  }, []);

  const reset = useCallback(() => commit(DOCK_WIDTH_DEFAULT), [commit]);

  return { width, resize, commit, reset };
}
