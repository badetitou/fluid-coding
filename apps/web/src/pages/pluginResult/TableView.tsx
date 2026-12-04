import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import type { PluginCell } from '@fluid-coding/contracts';
import { VirtualList } from '../structure/VirtualList';
import { COLUMN_MIN_WIDTH, ROW_HEIGHT, TABLE_VISIBLE_ROWS, capNote, cellText, plural } from './model';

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
    <div className="pr-table" style={style}>
      <div className="pr-scroll">
        <div className="pr-grid">
          <div className="pr-thead" aria-hidden="true">
            {columns.map((column, index) => (
              <span key={index} className="pr-th" title={column}>
                {column}
              </span>
            ))}
          </div>
          <VirtualList
            items={rows}
            rowHeight={ROW_HEIGHT}
            label={`Table of ${plural(totalRows, 'row')}, columns ${columns.join(', ')}`}
            renderRow={(row) => (
              <div className="pr-tr">
                {row.map((cell, index) => (
                  <span key={index} className="pr-td" data-kind={cell === null ? 'null' : typeof cell} title={typeof cell === 'string' ? cell : undefined}>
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
        <p key={note} className="pr-note">
          {note}
        </p>
      ))}
    </div>
  );
}
