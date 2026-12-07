import { useRef } from 'react';
import type { LedgerFindings } from '@fluid-coding/contracts';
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
    <section className="fl-dismissed" aria-labelledby="fl-dismissed-title">
      <h3 id="fl-dismissed-title" className="fl-dismissed-title" data-focus="dismissed" tabIndex={-1} ref={head}>
        Hidden by your verdicts: {plural(view.dismissed, 'finding')}
      </h3>
      <ul className="fl-dismissed-list">
        {view.dismissedKeys.map((key) => (
          <li key={`${key.rule}\u0000${key.repeatKey}`} className="fl-dismissed-row">
            <span className="fl-dismissed-text">
              <span className="fl-rule-name">{clean(key.rule)}</span> <code>{clean(key.repeatKey)}</code>
              <span className="pr-meta"> hides {plural(key.count, 'finding')}</span>
            </span>
            <button
              type="button"
              className="btn btn-small"
              aria-label={`Undo: show ${key.repeatKey} again`}
              onClick={() => {
                onUndo(key);
                head.current?.focus({ preventScroll: true });
              }}
            >
              Undo
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
