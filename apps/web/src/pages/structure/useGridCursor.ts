import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type RefObject } from 'react';
import {
  cursorOf,
  firstPosition,
  keyAction,
  locate,
  moveFocus,
  resolveCursor,
  scrollToColumn,
  type Cursor,
  type GridModel,
  type Position,
} from './model';

/**
 * The keyboard cursor of the matrix. It is stored by identity (column key and layer), so folding or
 * unfolding a group keeps focus on the same domain, its group, or its first domain. It moves between
 * cells that exist, keeps the column in view (the grid renders only the visible columns) and follows
 * the selected cell when that changes from outside.
 */
export function useGridCursor(grid: GridModel, selected: string | null, scroller: RefObject<HTMLDivElement | null>) {
  const [cursor, setCursor] = useState<Cursor | null>(null);
  const gridRef = useRef(grid);
  gridRef.current = grid;
  const position = resolveCursor(grid, cursor) ?? firstPosition(grid);

  const setActive = useCallback((next: Position) => setCursor(cursorOf(gridRef.current, next)), []);
  const reveal = useCallback(
    (column: number) => {
      const element = scroller.current;
      if (element) element.scrollLeft = scrollToColumn(column, element.scrollLeft, element.clientWidth);
    },
    [scroller],
  );

  // Only a change of the selection moves the cursor; a fold must not drag it back to the selected cell.
  useEffect(() => {
    const found = selected ? locate(gridRef.current, selected) : null;
    if (!found) return;
    setActive(found);
    reveal(found.column);
  }, [selected, reveal, setActive]);

  // After a rebuild the column index of the cursor can change: keep it in view.
  useEffect(() => {
    if (position) reveal(position.column);
  }, [position?.column, reveal]);

  const onKey = (event: KeyboardEvent, activate: (position: Position) => void, fold: (position: Position) => void) => {
    if (!position) return;
    const action = keyAction(event.key, { ctrl: event.ctrlKey, meta: event.metaKey, alt: event.altKey });
    if (action === null) return;
    if (action === 'activate') {
      event.preventDefault();
      activate(position);
    } else if (action === 'fold') {
      fold(position);
    } else {
      event.preventDefault();
      setActive(moveFocus(grid, position, action));
    }
  };

  return { position, setActive, onKey };
}
