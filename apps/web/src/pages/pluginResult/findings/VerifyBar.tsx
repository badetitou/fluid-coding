import { Button } from '@/components/ui/button';
import { useEffect, useState } from 'react';
import { Loader2 } from 'lucide-react';
import { BOX, DISABLED, NOTE, ROW } from '../styles';
import { Details, NOTICE, NOTICE_ERROR } from './LedgerNotice';
import { clean, type Failure, type VerifySummary } from './model';

interface VerifyBarProps {
  count: number;
  running: boolean;
  summary: VerifySummary | null;
  error: Failure | null;
  /** Set when nothing is listed to verify: says why (for example, files not viewed yet). */
  empty: string | null;
  onVerify: () => void;
  onDismissError: () => void;
}

function useElapsed(running: boolean): number {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    if (!running) return undefined;
    setSeconds(0);
    const timer = setInterval(() => setSeconds((n) => n + 1), 1000);
    return () => clearInterval(timer);
  }, [running]);
  return seconds;
}

/** "Verify the top findings": busy with elapsed time, the outcome with its budget, or a plain-English error. */
export function VerifyBar({ count, running, summary, error, empty, onVerify, onDismissError }: VerifyBarProps) {
  const elapsed = useElapsed(running);
  if (empty !== null && !running && !summary && !error) return <p className={NOTE}>{empty}</p>;
  return (
    <div className={BOX} aria-busy={running}>
      <div className={ROW}>
        <Button type="button" variant="outline" size="xs" className={DISABLED} aria-disabled={running || count === 0} onClick={() => !running && count > 0 && onVerify()}>
          {running ? <Loader2 className="animate-spin motion-reduce:animate-none" aria-hidden="true" /> : null}
          {running ? `Verifying… ${elapsed} s` : `Verify the top ${count}`}
        </Button>
        <span className={NOTE}>
          {running
            ? 'Writing tests and running them on the branch and the base. This can take several minutes; you can keep reviewing.'
            : count === 0
              ? 'Every listed finding was already tried in this visit.'
              : 'Runs your project test command and an agent, from this computer only. Results last until you leave this page.'}
        </span>
      </div>
      {error ? (
        <div className={`${NOTICE} ${NOTICE_ERROR}`} role="alert">
          <span className="min-w-0 flex-[1_1_220px]">
            {error.text}
            <Details text={error.details} />
          </span>
          <Button type="button" variant="outline" size="xs" onClick={onDismissError}>Dismiss</Button>
        </div>
      ) : null}
      {summary && !running ? (
        <div className={NOTE} role="status">
          <p>{summary.tested}. {clean(summary.scope)}.</p>
          {summary.failed.length > 0 ? <p>{summary.failed.map((f) => f.text).join(' ')}</p> : null}
        </div>
      ) : null}
    </div>
  );
}
