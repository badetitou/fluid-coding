import { useRef, useState, type KeyboardEvent } from 'react';
import type { TaskChild } from '@fluid-coding/contracts';
import { childRowLabel, childWindow, nextRow } from '../lib/taskNesting';
import { statusLabel } from '../lib/tasks';
import { cn } from '@/lib/utils';
import { Button } from './ui/button';

interface TaskChildListProps {
  items: TaskChild[];
  total: number;
  limit: number;
  /** The row marked as the one in view (a sibling in the panel). */
  currentKey?: string;
  onOpen: (key: string) => void;
  /** Escape from a row: the card returns focus to its chevron. */
  onEscape?: () => void;
  /** Wrap titles over two lines (panel) instead of one (card). */
  wrap?: boolean;
}

const dotTone: Partial<Record<TaskChild['status'], string>> = {
  in_progress: 'bg-primary',
  in_review: 'bg-primary',
  done: 'bg-success',
};

/** Child rows of a parent, inside its card or in the task panel. Rows open the child; none is draggable. */
export function TaskChildList({ items, total, limit, currentKey, onOpen, onEscape, wrap = false }: TaskChildListProps) {
  const [showAll, setShowAll] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  const view = childWindow(items, total, limit, showAll);

  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    if (event.key === 'Escape' && onEscape) {
      event.stopPropagation();
      onEscape();
      return;
    }
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    const rows = Array.from(list.current?.querySelectorAll<HTMLButtonElement>('button[data-slot="task-child-row"]') ?? []);
    const index = rows.findIndex((row) => row === document.activeElement);
    event.preventDefault();
    rows[nextRow(index, event.key, rows.length)]?.focus();
  };

  return (
    <div className="grid gap-1" data-slot="task-children">
      <ul className="m-0 grid max-h-60 list-none gap-0.5 overflow-y-auto p-0" ref={list} onKeyDown={onKeyDown}>
        {view.rows.map((child) => (
          <li key={child.key}>
            <button
              type="button"
              data-slot="task-child-row"
              className="grid min-h-6.5 w-full grid-cols-[8px_auto_minmax(0,1fr)_auto] items-center gap-2 rounded-sm px-1.5 py-1 text-left text-sm text-muted-foreground outline-none transition-colors hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring aria-[current=true]:bg-accent aria-[current=true]:shadow-[inset_2px_0_0_var(--primary)] max-[480px]:min-h-10 max-[480px]:grid-cols-[8px_auto_minmax(0,1fr)]"
              aria-label={childRowLabel(child)}
              aria-current={child.key === currentKey ? 'true' : undefined}
              onClick={() => onOpen(child.key)}
            >
              <span className={cn('size-2 rounded-full bg-border', dotTone[child.status])} aria-hidden="true" />
              <span className="font-mono text-muted-foreground">#{child.number ?? '?'}</span>
              <span
                className={cn('min-w-0 truncate', wrap && 'line-clamp-2 whitespace-normal [overflow-wrap:anywhere]')}
                title={child.title}
              >
                {child.title}
              </span>
              <span className="whitespace-nowrap max-[480px]:hidden">{statusLabel(child.status)}</span>
            </button>
          </li>
        ))}
      </ul>
      {view.hidden > 0 ? (
        <Button variant="outline" size="xs" className="justify-self-start" onClick={() => setShowAll(true)}>
          Show all {items.length}
        </Button>
      ) : null}
      {view.unlisted > 0 ? <p className="text-sm text-muted-foreground">{view.unlisted} more not listed here</p> : null}
    </div>
  );
}
