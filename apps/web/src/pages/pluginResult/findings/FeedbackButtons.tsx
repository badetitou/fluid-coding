import type { Verdict } from '@fluid-coding/contracts';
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
    <div className="fl-verdicts" role="group" aria-label="Your verdict on this finding">
      {VERDICTS.map((v) => (
        <button
          key={v.verdict}
          type="button"
          className="btn btn-small fl-verdict"
          aria-pressed={verdict === v.verdict}
          aria-keyshortcuts={v.key.toUpperCase()}
          title={`${v.hint} (key ${v.key.toUpperCase()})`}
          onClick={() => onVerdict(v.verdict)}
        >
          {v.label}
          <kbd className="fl-key" aria-hidden="true">{v.key.toUpperCase()}</kbd>
        </button>
      ))}
    </div>
  );
}
