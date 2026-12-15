import type { NeedsYouItem, Now } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';
import {
  actionFor, itemText, NEEDS_YOU_LABEL, railFacts, railStatus, runningLabel, truncate, waitingLabel, type RailAction,
} from './railModel';

interface AmbientRailViewProps {
  now: Now | null;
  loading: boolean;
  error: string | null;
  onAction: (action: RailAction, item: NeedsYouItem) => void;
  onRetry: () => void;
}

const control =
  'inline-flex shrink-0 items-center rounded-sm outline-none hover:text-primary focus-visible:ring-[3px] focus-visible:ring-ring/50';

/** Ambient agent rail inside the status bar: counts, the first decision waiting, one inline action. */
export function AmbientRailView({ now, loading, error, onAction, onRetry }: AmbientRailViewProps) {
  const status = railStatus(now, loading, error);
  const { running, waiting, asking, first } = railFacts(now);
  const text = first ? itemText(first) : '';
  const act = first ? actionFor(first) : null;
  return (
    <div className="flex min-w-0 items-center gap-2.5 whitespace-nowrap max-[720px]:shrink-0" data-status={status} data-testid="ambient-rail">
      {/* Fixed-height live region: counts change without moving the bar. */}
      <span className="inline-flex min-w-0 shrink-0 items-center gap-2.5" role="status" aria-live="polite" aria-atomic="true">
        {status === 'loading' ? (
          <span className="inline-block h-3 w-24 rounded-sm bg-muted" aria-hidden="true" />
        ) : status === 'unavailable' ? (
          <span>Agent status unavailable</span>
        ) : (
          <>
            {running > 0 ? (
              <span className="inline-flex items-center gap-1.5">
                <span
                  className="inline-block size-[7px] rounded-full bg-success motion-safe:animate-pulse"
                  data-testid="rail-pulse"
                  aria-hidden="true"
                />
                {runningLabel(running)}
              </span>
            ) : null}
            {asking ? <span className="font-medium text-warning" data-testid="rail-asking">{NEEDS_YOU_LABEL}</span> : null}
            {waiting > 0 ? <span className="text-foreground">{waitingLabel(waiting)}</span> : null}
          </>
        )}
      </span>
      {status === 'stale' ? <span className="text-warning">Agent status is stale</span> : null}
      {status === 'stale' || status === 'unavailable' ? (
        <button type="button" className={cn(control, 'text-warning underline')} onClick={onRetry}>
          Retry
        </button>
      ) : null}
      {first && act ? (
        <>
          {text ? (
            <span className="min-w-0 max-w-[40ch] truncate max-[480px]:hidden" title={truncate(text, 300)}>
              {truncate(text, 80)}
            </span>
          ) : null}
          <button
            type="button"
            className={cn(control, 'rounded-md border px-2 py-px font-medium text-foreground')}
            aria-label={text ? `${act.label}: ${truncate(text, 80)}` : act.label}
            onClick={() => onAction(act.action, first)}
          >
            {act.label}
          </button>
        </>
      ) : null}
    </div>
  );
}
