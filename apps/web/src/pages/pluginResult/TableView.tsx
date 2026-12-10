import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import type { PluginCell } from '@fluid-coding/contracts';
import { VirtualList } from '../structure/VirtualList';
import { COLUMN_MIN_WIDTH, ROW_HEIGHT, TABLE_VISIBLE_ROWS, capNote, cellText, cellTitle, plural } from './model';
import { NOTE, VROWS } from './styles';
import { cn } from '@/lib/utils';

interface TableViewProps {
  columns: string[];
  rows: PluginCell[][];
  totalRows: number;
  totalColumns: number;
}

/**
 * The `table` shape. Rows are virtualised (only the visible ones are in the DOM, one tab stop, arrow
 * keys move the cursor), so a table of thousands of rows costs the same as one of ten. The grid scrolls
 * sideways on a narrow screen and the header scrolls with it.
 */
export function TableView({ columns, rows, totalRows, totalColumns }: TableViewProps) {
  const style = {
    '--pr-cols': `repeat(${columns.length}, minmax(${COLUMN_MIN_WIDTH}px, 1fr))`,
    '--pr-min': `${columns.length * COLUMN_MIN_WIDTH}px`,
    '--pr-h': `${Math.min(rows.length, TABLE_VISIBLE_ROWS) * ROW_HEIGHT + 2}px`,
  } as CSSProperties;
  const notes = [
    capNote(rows.length, totalRows, 'row'),
    totalColumns > columns.length ? `Showing the first ${columns.length} of ${plural(totalColumns, 'column')}.` : null,
  ].filter((note): note is string => note !== null);
  return (
    <div className={'flex min-w-0 flex-col gap-2'} style={style}>
      <div className="overflow-x-auto rounded-md border bg-(--bg-2)">
        <div className="min-w-(--pr-min)">
          <div
            className="box-border grid min-w-0 grid-cols-(--pr-cols) gap-2 overflow-hidden border-b bg-muted px-[9px] [scrollbar-gutter:stable]"
            aria-hidden="true"
          >
            {columns.map((column, index) => (
              <span key={index} className="overflow-hidden py-2 text-sm font-bold text-ellipsis whitespace-nowrap text-muted-foreground" title={column}>
                {column}
              </span>
            ))}
          </div>
          <VirtualList
            className={cn(VROWS, 'rounded-none border-0 [scrollbar-gutter:stable] [&_.vlist-row:hover]:bg-muted')}
            items={rows}
            rowHeight={ROW_HEIGHT}
            label={`Table of ${plural(totalRows, 'row')}, columns ${columns.join(', ')}`}
            renderRow={(row) => (
              <div className="grid min-w-0 flex-auto grid-cols-(--pr-cols) gap-2">
                {row.map((cell, index) => (
                  <span key={index} className="min-w-0 truncate text-base data-[kind=null]:text-muted-foreground data-[kind=number]:tabular-nums" data-kind={cell === null ? 'null' : typeof cell} title={cellTitle(cell)}>
                    <span className="sr-only">{columns[index]}: </span>
                    {cellText(cell)}
                  </span>
                ))}
              </div>
            )}
          />
        </div>
      </div>
      {notes.map((note) => (
        <p key={note} className={NOTE}>
          {note}
        </p>
      ))}
    </div>
  );
}
