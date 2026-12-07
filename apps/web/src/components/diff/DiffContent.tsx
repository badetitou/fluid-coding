import { useEffect } from 'react';
import { DiffRowView } from './DiffRows';
import type { DiffRow } from './model';
import { useWindowedRows } from './useWindowedRows';

export interface Jump {
  /** Index in `rows`. */
  row: number;
  /** Changes on every request, so asking for the same row twice still moves. */
  nonce: number;
}

interface DiffContentProps {
  rows: readonly DiffRow[];
  opened: ReadonlySet<string>;
  /** Switches the shared scroll width to soft-wrapped lines. */
  wrap: boolean;
  onToggle: (key: string) => void;
  jump: Jump | null;
}

/**
 * The scrolling body of a diff. Only the rows near the viewport are in the DOM (a 5,000-line diff keeps
 * about 80); the region is one tab stop whose arrow keys scroll it, and chips and folds are real buttons.
 */
export function DiffContent({ rows, opened, wrap, onToggle, jump }: DiffContentProps) {
  const keys = rows.map((row) => row.key);
  const win = useWindowedRows(keys, wrap);
  const { box, scrollToRow } = win;

  // "Next annotation": scroll the row in, then (once it is rendered) put focus on its button.
  useEffect(() => {
    if (!jump) return;
    scrollToRow(jump.row);
    const frame = requestAnimationFrame(() => {
      const key = rows[jump.row]?.key;
      const node = [...(box.current?.querySelectorAll<HTMLElement>('[data-row]') ?? [])].find((el) => el.dataset['row'] === key);
      node?.querySelector<HTMLElement>('button')?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
    // Only a new request moves; `rows` changing under an old one must not.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [jump?.nonce]);

  return (
    <div
      ref={box}
      className="diff-body"
      role="region"
      tabIndex={0}
      aria-label="Diff lines, scrollable"
      aria-rowcount={rows.length}
      onScroll={win.onScroll}
    >
      <div className={wrap ? 'diff-content is-wrapped' : 'diff-content'} style={{ paddingTop: win.before, paddingBottom: win.after }}>
        {rows.slice(win.first, win.last).map((row) => (
          <DiffRowView key={row.key} row={row} opened={opened} onToggle={onToggle} />
        ))}
      </div>
    </div>
  );
}
