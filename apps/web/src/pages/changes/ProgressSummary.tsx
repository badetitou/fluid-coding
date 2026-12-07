import type { ProgressCounts } from './model';

interface ProgressSummaryProps {
  counts: ProgressCounts;
  loading: boolean;
  error: string | null;
  recovered: boolean;
  onNext(): void;
  onRetry(): void;
}

const share = (part: number, total: number): number => (total === 0 ? 0 : part / total);

/** Counters, a stacked bar (transform only) and the `n` button. Failures stay visible with a retry. */
export function ProgressSummary({ counts, loading, error, recovered, onNext, onRetry }: ProgressSummaryProps) {
  const { total, viewed, skimmed, changed, done } = counts;
  const left = counts.unviewed + changed;
  const layers = [
    { tone: 'changed', value: share(viewed + skimmed + changed, total) },
    { tone: 'skimmed', value: share(viewed + skimmed, total) },
    { tone: 'viewed', value: share(viewed, total) },
  ];
  return (
    <div className="progress-summary" aria-busy={loading}>
      <div className="progress-head">
        <strong aria-live="polite">{loading ? 'Loading progress…' : `${done} / ${total} viewed`}</strong>
        <button type="button" className="btn btn-small btn-primary" disabled={loading || left === 0} onClick={onNext}>
          {left === 0 && !loading ? (
            'All viewed'
          ) : (
            <>
              Next unviewed <kbd>n</kbd>
            </>
          )}
        </button>
      </div>
      <div
        className="progress-bar"
        role="progressbar"
        aria-label="Review progress"
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={done}
      >
        {layers.map((layer) => (
          <i key={layer.tone} data-tone={layer.tone} style={{ transform: `scaleX(${layer.value})` }} />
        ))}
      </div>
      {loading ? null : (
        <p className="progress-legend">
          <span data-tone="viewed">viewed {viewed}</span>
          <span data-tone="skimmed">skimmed {skimmed}</span>
          <span data-tone="changed">changed since {changed}</span>
          <span>unviewed {counts.unviewed}</span>
        </p>
      )}
      {recovered ? (
        <p className="progress-note" role="status">
          The saved marks could not be read and were set aside. Progress starts again.
        </p>
      ) : null}
      {error ? (
        <p className="settings-error progress-error" role="alert">
          {error}{' '}
          <button type="button" className="btn btn-small" onClick={onRetry}>
            Retry
          </button>
        </p>
      ) : null}
    </div>
  );
}
