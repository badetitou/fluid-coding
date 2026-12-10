import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { useState } from 'react';
import { Link } from 'react-router-dom';
import type { LedgerFindings } from '@fluid-coding/contracts';
import { BOX, NOTE, ROW } from '../styles';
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
    <div className={BOX}>
      <div className={ROW}>
        <Label className="gap-2 font-medium">
          <Switch size="sm" checked={blindFirst} onCheckedChange={onChange} />
          Blind first: {blindFirst ? 'on' : 'off'}
        </Label>
        <span className={NOTE}>
          {blindFirst ? 'Findings of a file appear after you mark it viewed or skimmed, so they do not steer your own read.' : 'Findings show at once, before you read the file.'}
        </span>
      </div>
      {total > 0 ? (
        <>
          <p className={NOTE} role="status">{withheldLine(total, view.withheld.length)} ({view.withheld.length === 1 ? '1 file' : `${view.withheld.length} files`}). They are counted, not dropped.</p>
          <ul className="m-0 flex list-none flex-col gap-1 p-0 text-sm" aria-label="Findings withheld per file">
            {files.map((w) => (
              <li key={w.path} className="[overflow-wrap:anywhere]">
                <Link to={diffLink({ path: w.path, line: 1, side: 'new' })} className="font-mono text-sm text-primary [overflow-wrap:anywhere] hover:underline">{clean(w.path)}</Link>
                <span className="text-muted-foreground"> {withheldLine(w.count)}</span>
              </li>
            ))}
          </ul>
          {view.withheld.length > FIRST ? (
            <Button type="button" variant="outline" size="xs" aria-expanded={all} onClick={() => setAll(!all)}>
              {all ? 'Show fewer files' : `Show all ${view.withheld.length} files`}
            </Button>
          ) : null}
        </>
      ) : null}
    </div>
  );
}
