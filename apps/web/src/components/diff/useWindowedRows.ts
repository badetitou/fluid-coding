import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { offsetsOf, windowOf } from './model';

const FALLBACK_VIEWPORT = 640;
const DEFAULT_ROW = 22;
const OVERSCAN = 12;

export interface RowWindow {
  box: RefObject<HTMLDivElement | null>;
  first: number;
  last: number;
  before: number;
  after: number;
  onScroll: () => void;
  scrollToRow: (index: number) => void;
}

/**
 * Windowing with measured row heights: rows keep their natural height (soft-wrapped lines are taller);
 * a row not measured yet counts as the mean of the measured. Two spacers stand in for the rows left
 * out, so native scrolling, text selection and keyboard scrolling keep working.
 */
export function useWindowedRows(keys: readonly string[], wrap: boolean): RowWindow {
  const box = useRef<HTMLDivElement>(null);
  const heights = useRef(new Map<string, number>());
  const width = useRef(0);
  const [version, setVersion] = useState(0);
  const [view, setView] = useState({ top: 0, height: FALLBACK_VIEWPORT });

  const offsets = useMemo(() => {
    void version; // the change signal of the mutable height map
    let sum = 0;
    for (const h of heights.current.values()) sum += h;
    const estimate = heights.current.size > 0 ? sum / heights.current.size : DEFAULT_ROW;
    return offsetsOf(keys, heights.current, estimate);
  }, [keys, version]);
  const [first, last] = windowOf(offsets, view.top, view.height, OVERSCAN);

  // Soft wrapping changes every height, and so does the box width: forget them.
  useEffect(() => {
    heights.current.clear();
    setVersion((v) => v + 1);
  }, [wrap]);
  useEffect(() => {
    const element = box.current;
    if (!element || typeof ResizeObserver === 'undefined') return undefined;
    const observer = new ResizeObserver(() => {
      setView((v) => ({ ...v, height: element.clientHeight || FALLBACK_VIEWPORT }));
      if (width.current !== 0 && width.current !== element.clientWidth) {
        heights.current.clear();
        setVersion((v) => v + 1);
      }
      width.current = element.clientWidth;
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  // Read the height of the rows on screen; a change renders once more with exact offsets.
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    let changed = false;
    for (const node of element.querySelectorAll<HTMLElement>('[data-row]')) {
      const key = node.dataset['row'] as string;
      const height = node.getBoundingClientRect().height;
      if (height > 0 && Math.abs((heights.current.get(key) ?? -1) - height) > 0.5) {
        heights.current.set(key, height);
        changed = true;
      }
    }
    if (changed) setVersion((v) => v + 1);
  });

  const onScroll = useCallback(() => {
    const element = box.current;
    if (element) setView((v) => (v.top === element.scrollTop ? v : { ...v, top: element.scrollTop }));
  }, []);
  const scrollToRow = useCallback(
    (index: number) => {
      const element = box.current;
      if (!element) return;
      element.scrollTop = Math.max(0, (offsets[index] as number) - element.clientHeight / 3);
      setView((v) => ({ ...v, top: element.scrollTop }));
    },
    [offsets],
  );

  const total = offsets[keys.length] as number;
  return { box, first, last, before: offsets[first] as number, after: total - (offsets[last] as number), onScroll, scrollToRow };
}
