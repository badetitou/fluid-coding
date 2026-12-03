import { useCallback, useEffect, useState, type KeyboardEvent, type RefObject } from 'react';
import {
  firstPosition,
  locate,
  moveFocus,
  scrollToColumn,
  validPosition,
  type Direction,
  type GridModel,
  type Position,
} from './model';

const KEYS: Record<string, Direction> = {
  ArrowLeft: 'left',
  ArrowRight: 'right',
  ArrowUp: 'up',
  ArrowDown: 'down',
  Home: 'home',
  End: 'end',
};

/**
 * The keyboard cursor of the matrix. It moves between cells that exist, keeps the column in view (the
 * grid renders only the visible columns) and follows the selected cell when it changes from outside.
 */
export function useGridCursor(grid: GridModel, selected: string | null, scroller: RefObject<HTMLDivElement | null>) {
  const [active, setActive] = useState<Position | null>(null);
  const position = validPosition(grid, active) ?? firstPosition(grid);

  const reveal = useCallback(
    (column: number) => {
      const element = scroller.current;
      if (element) element.scrollLeft = scrollToColumn(column, element.scrollLeft, element.clientWidth);
    },
    [scroller],
  );

  useEffect(() => {
    const found = selected ? locate(grid, selected) : null;
    if (!found) return;
    setActive(found);
    reveal(found.column);
  }, [grid, selected, reveal]);

  const onKey = (event: KeyboardEvent, activate: (position: Position) => void, fold: (position: Position) => void) => {
    if (!position) return;
    const direction = KEYS[event.key];
    if (direction) {
      event.preventDefault();
      const next = moveFocus(grid, position, direction);
      setActive(next);
      reveal(next.column);
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      activate(position);
    } else if (event.key.toLowerCase() === 'g') {
      fold(position);
    }
  };

  return { position, setActive, onKey };
}
