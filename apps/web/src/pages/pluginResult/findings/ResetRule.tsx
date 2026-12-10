import { Button } from '@/components/ui/button';
import { useState } from 'react';
import { NOTE } from '../styles';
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
      <Button type="button" variant="outline" size="xs" onClick={() => setAsking(true)} title={`Forget every verdict on ${rule}`}>
        Reset rule
      </Button>
    );
  }
  return (
    <span className="inline-flex flex-wrap items-center gap-x-2 gap-y-1.5" role="group" aria-label={`Reset ${rule}`}>
      <span className={NOTE}>Forget {plural(verdicts, 'verdict')} on this rule?</span>
      <Button
        type="button"
        variant="destructive" size="xs"
        autoFocus
        onClick={() => {
          setAsking(false);
          onReset();
        }}
      >
        Forget them
      </Button>
      <Button type="button" variant="outline" size="xs" onClick={() => setAsking(false)}>
        Keep
      </Button>
    </span>
  );
}
