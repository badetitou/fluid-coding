import { useEffect, useId, useRef, useState, type CSSProperties } from 'react';
import { MatrixColumnHeader } from './MatrixColumnHeader';
import {
  COLUMN_WIDTH,
  HEADER_HEIGHT,
  LABEL_WIDTH,
  ROW_HEIGHT,
  heat,
  impactLabel,
  maxSize,
  slotImpact,
  visibleRange,
  type GridModel,
  type ImpactMark,
} from './model';
import { useGridCursor } from './useGridCursor';

interface GridProps {
  grid: GridModel;
  /** Null when the impact overlay is off. */
  marks: Map<string, ImpactMark> | null;
  selected: string | null;
  onSelect: (cellId: string) => void;
  onToggleGroup: (group: string) => void;
}

/** Layers as rows and domains as columns. Only the columns in view (plus an overscan) are in the DOM. */
export function MatrixGrid({ grid, marks, selected, onSelect, onToggleGroup }: GridProps) {
  const id = useId();
  const scroller = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ left: 0, width: 960 });
  const { position, setActive, onKey } = useGridCursor(grid, selected, scroller);

  useEffect(() => {
    const element = scroller.current;
    if (!element || typeof ResizeObserver === 'undefined') return undefined;
    const observer = new ResizeObserver(() => setView((value) => ({ ...value, width: element.clientWidth || value.width })));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const [first, last] = visibleRange(view.left, view.width, grid.columns.length);
  const visible = grid.columns.slice(first, last);
  const max = maxSize(grid);
  const cellId = (column: number, row: number) => `${id}-c${column}r${row}`;
  const activate = (at: { column: number; row: number }) => {
    const column = grid.columns[at.column];
    const slot = column?.cells[grid.rows[at.row]?.id ?? ''];
    if (!column || !slot) return;
    if (column.kind === 'group') onToggleGroup(column.group);
    else onSelect(slot.id);
  };
  const fold = (at: { column: number }) => {
    const column = grid.columns[at.column];
    if (column?.collapsible) onToggleGroup(column.group);
  };

  return (
    <div
      ref={scroller}
      className="mgrid"
      role="grid"
      tabIndex={0}
      aria-label="Structure matrix: layers by domains"
      aria-rowcount={grid.rows.length + 1}
      aria-colcount={grid.columns.length + 1}
      aria-activedescendant={position ? cellId(position.column, position.row) : undefined}
      onScroll={(event) => {
        const left = event.currentTarget.scrollLeft;
        setView((value) => ({ ...value, left }));
      }}
      onKeyDown={(event) => onKey(event, activate, fold)}
    >
      <div className="mgrid-canvas" style={{ width: LABEL_WIDTH + grid.columns.length * COLUMN_WIDTH }}>
        <div role="row" aria-rowindex={1} className="mgrid-head" style={{ height: HEADER_HEIGHT }}>
          <div role="columnheader" aria-colindex={1} className="mgrid-corner">Layer</div>
          <div className="mgrid-heads" style={{ left: LABEL_WIDTH }}>
            {visible.map((column, offset) => (
              <MatrixColumnHeader key={column.key} column={column} index={first + offset} left={(first + offset) * COLUMN_WIDTH} onToggleGroup={onToggleGroup} />
            ))}
          </div>
        </div>
        {grid.rows.map((row, rowIndex) => (
          <div role="row" key={row.id} aria-rowindex={rowIndex + 2} className="mgrid-row" style={{ height: ROW_HEIGHT }}>
            <div role="rowheader" className="mgrid-rowhead" title={row.label}>{row.label}</div>
            {visible.map((column, offset) => {
              const slot = column.cells[row.id];
              if (!slot) return null;
              const index = first + offset;
              const mark = marks ? slotImpact(slot.cellIds, marks) : null;
              const isActive = position?.column === index && position.row === rowIndex;
              const chosen = selected !== null && slot.cellIds.includes(selected) && column.kind === 'domain';
              const label = `${column.label}, ${row.label}: ${slot.size} entities${mark ? `, ${impactLabel(mark)}` : ''}`;
              return (
                <div
                  key={column.key}
                  id={cellId(index, rowIndex)}
                  role="gridcell"
                  aria-colindex={index + 2}
                  aria-selected={chosen}
                  aria-label={label}
                  title={label}
                  className="mgrid-cell"
                  data-active={isActive || undefined}
                  data-impact={mark?.status}
                  data-group={column.kind === 'group' || undefined}
                  style={{ transform: `translateX(${LABEL_WIDTH + index * COLUMN_WIDTH}px)`, '--heat': heat(slot.size, max) } as CSSProperties}
                  onClick={() => {
                    setActive({ column: index, row: rowIndex });
                    if (column.kind === 'group') onToggleGroup(column.group);
                    else onSelect(slot.id);
                  }}
                >
                  <span className="mgrid-size">{slot.size}</span>
                  {mark ? <span className="mgrid-mark" aria-hidden="true">{mark.status === 'changed' ? 'Δ' : `+${mark.distance}`}</span> : null}
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}
