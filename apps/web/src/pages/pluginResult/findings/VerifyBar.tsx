import { useEffect, useState } from 'react';
import { Details } from './LedgerNotice';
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
  if (empty !== null && !running && !summary && !error) return <p className="pr-note fl-verify-empty">{empty}</p>;
  return (
    <div className="fl-verify" aria-busy={running}>
      <div className="fl-blind-row">
        <button type="button" className="btn btn-small" aria-disabled={running || count === 0} onClick={() => !running && count > 0 && onVerify()}>
          {running ? `Verifying… ${elapsed} s` : `Verify the top ${count}`}
        </button>
        <span className="pr-note">
          {running
            ? 'Writing tests and running them on the branch and the base. This can take several minutes; you can keep reviewing.'
            : count === 0
              ? 'Every listed finding was already tried in this visit.'
              : 'Runs your project test command and an agent, from this computer only. Results last until you leave this page.'}
        </span>
      </div>
      {error ? (
        <div className="fl-notice is-error" role="alert">
          <span>
            {error.text}
            <Details text={error.details} />
          </span>
          <button type="button" className="btn btn-small" onClick={onDismissError}>Dismiss</button>
        </div>
      ) : null}
      {summary && !running ? (
        <div className="pr-note" role="status">
          <p>{summary.tested}. {clean(summary.scope)}.</p>
          {summary.failed.length > 0 ? <p>{summary.failed.map((f) => f.text).join(' ')}</p> : null}
        </div>
      ) : null}
    </div>
  );
}
