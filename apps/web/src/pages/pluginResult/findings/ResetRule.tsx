import { useState } from 'react';
import { plural } from '../model';

interface ResetRuleProps {
  rule: string;
  verdicts: number;
  onReset: () => void;
}

/** "Reset rule" asks once, inline: it forgets every verdict of the rule (clearRule) and ends probation. */
export function ResetRule({ rule, verdicts, onReset }: ResetRuleProps) {
  const [asking, setAsking] = useState(false);
  if (verdicts === 0) return null;
  if (!asking) {
    return (
      <button type="button" className="btn btn-small" onClick={() => setAsking(true)} title={`Forget every verdict on ${rule}`}>
        Reset rule
      </button>
    );
  }
  return (
    <span className="fl-confirm" role="group" aria-label={`Reset ${rule}`}>
      <span className="pr-meta">Forget {plural(verdicts, 'verdict')} on this rule?</span>
      <button
        type="button"
        className="btn btn-small btn-danger"
        autoFocus
        onClick={() => {
          setAsking(false);
          onReset();
        }}
      >
        Forget them
      </button>
      <button type="button" className="btn btn-small" onClick={() => setAsking(false)}>
        Keep
      </button>
    </span>
  );
}
