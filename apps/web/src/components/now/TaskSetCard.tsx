import { useEffect, useRef } from 'react';
import type { TaskIntakeSetItem } from '@fluid-coding/contracts';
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
    <section className="home-draft home-set" aria-label="Proposed issues">
      <h3 ref={heading} tabIndex={-1} className="home-draft-title">Proposed issues</h3>
      <p className="home-draft-summary">{setSummary(items)}</p>
      <ol className="home-set-list">
        {setRows(items).map(({ item, depth }) => {
          const relatedTitles = item.related.map((ref) => titles.get(ref)).filter(Boolean);
          const detail = firstLine(item.body);
          return (
            <li key={item.ref} className="home-set-item"
              style={{ marginLeft: `${Math.min(depth, MAX_INDENT_LEVEL) * INDENT_PX}px` }}>
              <span className="home-set-title">{item.title}</span>
              {item.parent ? <small> · child of {titles.get(item.parent)}</small> : null}
              {relatedTitles.length > 0 ? <small> · related to {relatedTitles.join(', ')}</small> : null}
              {detail ? <p className="home-set-body">{detail}</p> : null}
            </li>
          );
        })}
      </ol>
      <div className="home-draft-actions">
        <small>Creates on the local board: sets are not sent to the forge yet.</small>
        <div className="panel-actions">
          <button type="button" className="btn btn-small" disabled={busy} onClick={onDiscard}>
            Discard
          </button>
          <button type="button" className="btn btn-primary btn-small" disabled={busy} onClick={onCreate}>
            {busy ? 'Creating…' : 'Create issues'}
          </button>
        </div>
      </div>
    </section>
  );
}
