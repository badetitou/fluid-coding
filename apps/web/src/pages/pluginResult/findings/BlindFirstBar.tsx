import { useState } from 'react';
import { Link } from 'react-router-dom';
import type { LedgerFindings } from '@fluid-coding/contracts';
import { clean, diffLink, withheldLine, withheldTotal } from './model';

interface BlindFirstBarProps {
  view: LedgerFindings;
  blindFirst: boolean;
  onChange: (on: boolean) => void;
}

const FIRST = 5;

/** The blind-first switch of the project and, per file, how many findings wait for a "viewed" mark. */
export function BlindFirstBar({ view, blindFirst, onChange }: BlindFirstBarProps) {
  const [all, setAll] = useState(false);
  const files = all ? view.withheld : view.withheld.slice(0, FIRST);
  const total = withheldTotal(view);
  return (
    <div className="fl-blind">
      <div className="fl-blind-row">
        <button type="button" role="switch" aria-checked={blindFirst} className="btn btn-small fl-switch" onClick={() => onChange(!blindFirst)}>
          <span className="fl-switch-track" aria-hidden="true"><span className="fl-switch-thumb" /></span>
          Blind first: {blindFirst ? 'on' : 'off'}
        </button>
        <span className="pr-note">
          {blindFirst ? 'Findings of a file appear after you mark it viewed or skimmed, so they do not steer your own read.' : 'Findings show at once, before you read the file.'}
        </span>
      </div>
      {total > 0 ? (
        <>
          <p className="pr-note" role="status">{withheldLine(total, view.withheld.length)} ({view.withheld.length === 1 ? '1 file' : `${view.withheld.length} files`}). They are counted, not dropped.</p>
          <ul className="fl-withheld" aria-label="Findings withheld per file">
            {files.map((w) => (
              <li key={w.path}>
                <Link to={diffLink({ path: w.path, line: 1, side: 'new' })} className="fl-anchor">{clean(w.path)}</Link>
                <span className="pr-meta"> {withheldLine(w.count)}</span>
              </li>
            ))}
          </ul>
          {view.withheld.length > FIRST ? (
            <button type="button" className="btn btn-small" aria-expanded={all} onClick={() => setAll(!all)}>
              {all ? 'Show fewer files' : `Show all ${view.withheld.length} files`}
            </button>
          ) : null}
        </>
      ) : null}
    </div>
  );
}
