import { useEffect, useRef } from 'react';
import { cn } from '@/lib/utils';
import { DiffRowView } from './DiffRows';
import type { DiffRow } from './model';
import { retryOnFrames } from './retry';
import { useWindowedRows } from './useWindowedRows';

const FOCUS_FRAMES = 40;

export interface Jump {
  /** Index in `rows`. */
  row: number;
  /** Changes on every request, so asking for the same row twice still moves. */
  nonce: number;
  /** A row without a button (a code line) takes focus itself. */
  plain?: boolean;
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

  // "Next annotation": scroll the row in; until it is mounted keep scrolling (the offsets sharpen as rows
  // are measured), then put focus on its button. Bounded, so a row that never comes ends quietly.
  const latest = useRef({ rows, scrollToRow });
  latest.current = { rows, scrollToRow };
  useEffect(() => {
    if (!jump) return undefined;
    const target = jump.row;
    latest.current.scrollToRow(target);
    return retryOnFrames(() => {
      const key = latest.current.rows[target]?.key;
      const node = [...(box.current?.querySelectorAll<HTMLElement>('[data-row]') ?? [])].find((el) => el.dataset['row'] === key);
      const button = node?.querySelector<HTMLElement>('button');
      if (!button && node && jump.plain) {
        node.tabIndex = -1;
        node.focus();
        return true;
      }
      if (!button) {
        latest.current.scrollToRow(target);
        return false;
      }
      button.focus();
      return true;
    }, FOCUS_FRAMES);
    // Only a new request moves; `rows` changing under an old one must not.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [jump?.nonce]);

  return (
    <div
      ref={box}
      className="@container max-h-160 overflow-auto py-2 font-mono text-sm leading-[1.65] outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
      role="region"
      tabIndex={0}
      aria-label="Diff lines, scrollable"
      aria-rowcount={rows.length}
      onScroll={win.onScroll}
    >
      <div className={cn('group/diff w-full', wrap ? 'min-w-0' : 'min-w-max')} data-wrapped={wrap || undefined} style={{ paddingTop: win.before, paddingBottom: win.after }}>
        {rows.slice(win.first, win.last).map((row) => (
          <DiffRowView key={row.key} row={row} opened={opened} onToggle={onToggle} />
        ))}
      </div>
    </div>
  );
}
