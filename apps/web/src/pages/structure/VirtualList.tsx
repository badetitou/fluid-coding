import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { listWindow } from './model';

interface VirtualListProps<T> {
  items: T[];
  rowHeight: number;
  label: string;
  renderRow: (item: T, index: number) => ReactNode;
  /** Enter, Space or a click on a row. */
  onActivate?: (item: T, index: number) => void;
  /** Index of the row that is selected (not the keyboard cursor). */
  selected?: number;
  /** Extra classes of the scrolling box (its height, border). */
  className?: string;
}

const FALLBACK_HEIGHT = 320;

/**
 * A fixed-row-height list that renders only the rows in view. It is one tab stop: the keyboard cursor
 * lives in `aria-activedescendant`, so rows outside the window never need DOM focus.
 */
export function VirtualList<T>({ items, rowHeight, label, renderRow, onActivate, selected, className }: VirtualListProps<T>) {
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(FALLBACK_HEIGHT);
  const [cursor, setCursor] = useState(0);

  useEffect(() => {
    const element = box.current;
    if (!element || typeof ResizeObserver === 'undefined') return undefined;
    const observer = new ResizeObserver(() => setHeight(element.clientHeight || FALLBACK_HEIGHT));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const move = (next: number) => {
    const bounded = Math.max(0, Math.min(items.length - 1, next));
    setCursor(bounded);
    const element = box.current;
    if (!element) return;
    const top = bounded * rowHeight;
    if (top < element.scrollTop) element.scrollTop = top;
    else if (top + rowHeight > element.scrollTop + height) element.scrollTop = top + rowHeight - height;
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const page = Math.max(1, Math.floor(height / rowHeight) - 1);
    const steps: Record<string, number> = { ArrowDown: cursor + 1, ArrowUp: cursor - 1, PageDown: cursor + page, PageUp: cursor - page, Home: 0, End: items.length - 1 };
    const next = steps[event.key];
    if (next !== undefined) {
      event.preventDefault();
      move(next);
    } else if ((event.key === 'Enter' || event.key === ' ') && items[cursor] !== undefined) {
      event.preventDefault();
      onActivate?.(items[cursor] as T, cursor);
    }
  };

  const [first, last] = listWindow(scrollTop, height, items.length, rowHeight);
  const active = Math.min(cursor, Math.max(0, items.length - 1));
  return (
    <div
      ref={box}
      className={cn('vlist', className)}
      role="listbox"
      tabIndex={0}
      aria-label={label}
      aria-activedescendant={items.length > 0 ? `${id}-${active}` : undefined}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
      onKeyDown={onKeyDown}
    >
      <div className="vlist-space" style={{ height: items.length * rowHeight }}>
        {items.slice(first, last).map((item, offset) => {
          const index = first + offset;
          return (
            <div
              key={index}
              id={`${id}-${index}`}
              role="option"
              aria-selected={selected === index}
              data-cursor={index === active || undefined}
              className="vlist-row"
              style={{ height: rowHeight, transform: `translateY(${index * rowHeight}px)` }}
              onClick={() => {
                setCursor(index);
                onActivate?.(item, index);
              }}
            >
              {renderRow(item, index)}
            </div>
          );
        })}
      </div>
    </div>
  );
}
