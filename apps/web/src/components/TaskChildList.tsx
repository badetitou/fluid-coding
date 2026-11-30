import { useRef, useState, type KeyboardEvent } from 'react';
import type { TaskChild } from '@fluid-coding/contracts';
import { childRowLabel, childWindow, nextRow } from '../lib/taskNesting';
import { statusLabel } from '../lib/tasks';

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
    const rows = Array.from(list.current?.querySelectorAll<HTMLButtonElement>('button.task-child-row') ?? []);
    const index = rows.findIndex((row) => row === document.activeElement);
    event.preventDefault();
    rows[nextRow(index, event.key, rows.length)]?.focus();
  };

  return (
    <div className="task-children">
      <ul className="task-child-list" ref={list} onKeyDown={onKeyDown} data-wrap={wrap}>
        {view.rows.map((child) => (
          <li key={child.key}>
            <button
              type="button"
              className="task-child-row"
              aria-label={childRowLabel(child)}
              aria-current={child.key === currentKey ? 'true' : undefined}
              onClick={() => onOpen(child.key)}
            >
              <span className="task-child-dot" data-status={child.status} aria-hidden="true" />
              <span className="task-child-id">#{child.number ?? '?'}</span>
              <span className="task-child-title" title={child.title}>{child.title}</span>
              <span className="task-child-status">{statusLabel(child.status)}</span>
            </button>
          </li>
        ))}
      </ul>
      {view.hidden > 0 ? (
        <button type="button" className="task-child-more" onClick={() => setShowAll(true)}>
          Show all {items.length}
        </button>
      ) : null}
      {view.unlisted > 0 ? <p className="task-child-note">{view.unlisted} more not listed here</p> : null}
    </div>
  );
}
