import { useEffect, useRef } from 'react';
import type { TaskIntakeSetItem } from '@fluid-coding/contracts';
import { Button } from '../ui/button';
import { Card } from '../ui/card';
import { firstLine, setRows, setSummary } from '../../lib/taskSet';

/** Deeper children are indented no further than this, so long chains stay readable. */
const MAX_INDENT_LEVEL = 3;
const INDENT_PX = 16;

interface TaskSetCardProps {
  items: TaskIntakeSetItem[];
  /** True while the set is being created: both buttons wait. */
  busy: boolean;
  onCreate(): void;
  onDiscard(): void;
}

/** The whole proposed set, every issue listed, nothing created until the user confirms. */
export function TaskSetCard({ items, busy, onCreate, onDiscard }: TaskSetCardProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  // The card mounts when a set arrives: move focus there so the user can review it with the keyboard.
  useEffect(() => {
    heading.current?.focus();
  }, []);
  const titles = new Map(items.map((item) => [item.ref, item.title]));
  return (
    <Card role="region" aria-label="Proposed issues" className="min-w-0 gap-2 border-primary/45 px-3.5 py-3 animate-in fade-in-0 slide-in-from-bottom-1 motion-reduce:animate-none">
      <h3 ref={heading} tabIndex={-1} className="text-lg font-semibold outline-none [overflow-wrap:anywhere]">Proposed issues</h3>
      <p className="text-sm text-muted-foreground">{setSummary(items)}</p>
      <ol className="grid max-h-80 gap-2 overflow-y-auto">
        {setRows(items).map(({ item, depth }) => {
          const relatedTitles = item.related.map((ref) => titles.get(ref)).filter(Boolean);
          const detail = firstLine(item.body);
          return (
            <li key={item.ref} className="min-w-0 text-sm"
              style={{ marginLeft: `${Math.min(depth, MAX_INDENT_LEVEL) * INDENT_PX}px` }}>
              <span className="font-semibold [overflow-wrap:anywhere]">{item.title}</span>
              {item.parent ? <small className="text-muted-foreground"> · child of {titles.get(item.parent)}</small> : null}
              {relatedTitles.length > 0 ? <small className="text-muted-foreground"> · related to {relatedTitles.join(', ')}</small> : null}
              {detail ? <p className="text-muted-foreground [overflow-wrap:anywhere]">{detail}</p> : null}
            </li>
          );
        })}
      </ol>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <small className="text-sm text-muted-foreground">Creates on the local board: sets are not sent to the forge yet.</small>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" disabled={busy} onClick={onDiscard}>
            Discard
          </Button>
          <Button size="sm" disabled={busy} onClick={onCreate}>
            {busy ? 'Creating…' : 'Create issues'}
          </Button>
        </div>
      </div>
    </Card>
  );
}
