import { Button } from '@/components/ui/button';
import { useRef } from 'react';
import type { LedgerFindings } from '@fluid-coding/contracts';
import { NOTE } from '../styles';
import { plural } from '../model';
import { clean } from './model';

interface DismissedListProps {
  view: LedgerFindings;
  onUndo: (key: LedgerFindings['dismissedKeys'][number]) => void;
}

/** Findings hidden because a repeat key got "not useful" or "not a problem": counted, listed, undoable. */
export function DismissedList({ view, onUndo }: DismissedListProps) {
  const head = useRef<HTMLHeadingElement>(null);
  if (view.dismissedKeys.length === 0) return null;
  return (
    <section className="flex flex-col gap-1.5 rounded-lg border border-dashed px-3 py-2.5" aria-labelledby="fl-dismissed-title">
      <h3 id="fl-dismissed-title" className="m-0 text-base outline-none" data-focus="dismissed" tabIndex={-1} ref={head}>
        Hidden by your verdicts: {plural(view.dismissed, 'finding')}
      </h3>
      <ul className="m-0 flex list-none flex-col gap-1.5 p-0">
        {view.dismissedKeys.map((key) => (
          <li key={`${key.rule}\u0000${key.repeatKey}`} className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5">
            <span className="min-w-0 flex-[1_1_220px] [overflow-wrap:anywhere]">
              <span className="font-mono font-bold [overflow-wrap:anywhere]">{clean(key.rule)}</span> <code>{clean(key.repeatKey)}</code>
              <span className="text-muted-foreground"> hides {plural(key.count, 'finding')}</span>
            </span>
            <Button
              type="button"
              variant="outline" size="xs"
              aria-label={`Undo: show ${key.repeatKey} again`}
              onClick={() => {
                onUndo(key);
                head.current?.focus({ preventScroll: true });
              }}
            >
              Undo
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
