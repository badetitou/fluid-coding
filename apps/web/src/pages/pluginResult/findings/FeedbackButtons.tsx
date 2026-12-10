import { Button } from '@/components/ui/button';
import type { Verdict } from '@fluid-coding/contracts';
import { Check } from 'lucide-react';
import { VERDICTS } from './model';

interface FeedbackButtonsProps {
  verdict: Verdict | null;
  onVerdict: (verdict: Verdict) => void;
}

/**
 * The three verdicts of the Finding Ledger as toggle buttons. The pressed one is also written out
 * ("Marked: not useful"), so the state is never colour only; pressing it again takes it back.
 */
export function FeedbackButtons({ verdict, onVerdict }: FeedbackButtonsProps) {
  return (
    <div className="flex flex-wrap gap-1.5" role="group" aria-label="Your verdict on this finding">
      {VERDICTS.map((v) => (
        <Button
          key={v.verdict}
          type="button"
          variant={verdict === v.verdict ? 'secondary' : 'outline'}
          size="xs"
          className={verdict === v.verdict ? 'border-primary font-bold text-primary max-sm:flex-1' : 'max-sm:flex-1'}
          aria-pressed={verdict === v.verdict}
          aria-keyshortcuts={v.key.toUpperCase()}
          title={`${v.hint} (key ${v.key.toUpperCase()})`}
          onClick={() => onVerdict(v.verdict)}
        >
          {verdict === v.verdict ? <Check aria-hidden="true" /> : null}
          {v.label}
          <kbd className="ml-1 rounded-sm border px-1 font-mono text-xs text-muted-foreground max-sm:hidden" aria-hidden="true">
            {v.key.toUpperCase()}
          </kbd>
        </Button>
      ))}
    </div>
  );
}
