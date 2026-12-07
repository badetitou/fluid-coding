import { useEffect, useState } from 'react';
import type { VerifySummary } from './model';

interface VerifyBarProps {
  count: number;
  running: boolean;
  summary: VerifySummary | null;
  error: string | null;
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
export function VerifyBar({ count, running, summary, error, onVerify, onDismissError }: VerifyBarProps) {
  const elapsed = useElapsed(running);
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
        <p className="fl-notice is-error" role="alert">
          <span>{error}</span>
          <button type="button" className="btn btn-small" onClick={onDismissError}>Dismiss</button>
        </p>
      ) : null}
      {summary && !running ? (
        <div className="pr-note" role="status">
          <p>{summary.tested}. {summary.scope}.</p>
          {summary.failed.length > 0 ? <p>{summary.failed.length} attempt(s) failed: {summary.failed.map((f) => f.text).join(' ')}</p> : null}
        </div>
      ) : null}
    </div>
  );
}
