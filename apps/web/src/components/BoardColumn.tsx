import { useState, type ReactNode } from 'react';
import { ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { columnHints, columnLabels, dropStatusFor, type AgentColumn } from '../lib/boardColumns';
import type { BoardStatus } from '../lib/tasks';
import { Badge } from './ui/badge';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from './ui/collapsible';
import { Skeleton } from './ui/skeleton';

export type BoardLayout = 'board' | 'list';

interface BoardColumnProps<T> {
  column: AgentColumn;
  layout: BoardLayout;
  items: T[];
  renderItem: (item: T) => ReactNode;
  /** A card dropped here: the board runs the action of the matching status (#98). */
  onDrop: (key: string, status: BoardStatus) => void;
  loading?: boolean;
}

const accent: Record<AgentColumn, string> = {
  todo: '',
  needs_you: 'border-t-2 border-t-warning',
  running: 'border-t-2 border-t-primary',
  ready: 'border-t-2 border-t-info',
  done: 'border-t-2 border-t-success',
};

const cards = {
  board: 'grid min-w-0 grid-cols-[minmax(0,1fr)] content-start gap-2',
  list: 'grid min-w-0 grid-cols-[repeat(auto-fill,minmax(min(100%,280px),1fr))] content-start gap-2',
};

/** One Agent inbox column, or one full-width section of the list. Done starts collapsed. */
export function BoardColumn<T extends { key: string }>({ column, layout, items, renderItem, onDrop, loading = false }: BoardColumnProps<T>) {
  const [over, setOver] = useState(false);
  const status = dropStatusFor(column);
  const droppable = status !== null;
  const collapsible = column === 'done';
  return (
    <Collapsible defaultOpen={!collapsible} asChild>
      <section
        aria-label={columnLabels[column]}
        data-column={column}
        data-droppable={droppable}
        data-over={over}
        aria-busy={loading || undefined}
        className={cn(
          'flex min-w-0 snap-start flex-col gap-2 rounded-md border bg-[var(--column-bg)] p-2.5 transition-colors motion-reduce:transition-none data-[over=true]:border-primary data-[over=true]:bg-accent',
          layout === 'board' && 'min-h-56',
          accent[column],
        )}
        onDragOver={droppable ? (event) => { event.preventDefault(); event.dataTransfer.dropEffect = 'move'; setOver(true); } : undefined}
        onDragLeave={droppable ? () => setOver(false) : undefined}
        onDrop={droppable ? (event) => {
          event.preventDefault();
          setOver(false);
          const key = event.dataTransfer.getData('text/plain');
          if (key) onDrop(key, status);
        } : undefined}
      >
        <header className="flex items-center justify-between gap-2 border-b border-line-soft pb-1.5 text-sm font-bold">
          {collapsible ? (
            <CollapsibleTrigger className="group/done flex items-center gap-1 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
              <ChevronRight className="size-4 transition-transform group-data-[state=open]/done:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
              <h2>{columnLabels[column]}</h2>
            </CollapsibleTrigger>
          ) : (
            <h2>{columnLabels[column]}</h2>
          )}
          <Badge variant="secondary" className="min-w-5 text-muted-foreground">{items.length}</Badge>
        </header>
        <CollapsibleContent className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2">
          {loading ? (
            <ul className={cards[layout]} aria-hidden="true">
              {[0, 1, 2].map((slot) => <li key={slot}><Skeleton className="h-24 w-full" /></li>)}
            </ul>
          ) : (
            <ul className={cards[layout]}>{items.map(renderItem)}</ul>
          )}
          {!loading && items.length === 0 ? (
            <p className="rounded-md border border-dashed py-4 text-center text-sm text-muted-foreground">
              {droppable ? `${columnHints[column]}. Drop a task here` : columnHints[column]}
            </p>
          ) : null}
        </CollapsibleContent>
      </section>
    </Collapsible>
  );
}
