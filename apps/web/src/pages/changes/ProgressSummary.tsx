import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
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
    { tone: 'changed', className: 'bg-warning', value: share(viewed + skimmed + changed, total) },
    { tone: 'skimmed', className: 'bg-info', value: share(viewed + skimmed, total) },
    { tone: 'viewed', className: 'bg-success', value: share(viewed, total) },
  ];
  return (
    <div className="flex min-w-0 flex-col gap-1.5 border-b p-3 py-2 min-[721px]:gap-2 min-[721px]:py-3" aria-busy={loading}>
      <div className="flex flex-wrap items-center justify-between gap-2 max-[720px]:flex-nowrap">
        <strong aria-live="polite">{loading ? 'Loading progress…' : `${done} / ${total} viewed`}</strong>
        <Button type="button" size="xs" disabled={loading || left === 0} onClick={onNext}>
          {left === 0 && !loading ? (
            'All viewed'
          ) : (
            <>
              Next unviewed <kbd className="ml-1 rounded-sm border border-current px-1.5 font-mono text-xs">n</kbd>
            </>
          )}
        </Button>
      </div>
      <div
        className="relative h-2 overflow-hidden rounded-sm bg-line-soft"
        role="progressbar"
        aria-label="Review progress"
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={done}
      >
        {layers.map((layer) => (
          <i
            key={layer.tone}
            className={cn('absolute inset-0 origin-left transition-transform duration-200 ease-out motion-reduce:transition-none', layer.className)}
            style={{ transform: `scaleX(${layer.value})` }}
          />
        ))}
      </div>
      {loading ? null : (
        <p className="m-0 flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground max-[720px]:hidden">
          <span className="text-success">viewed {viewed}</span>
          <span className="text-info">skimmed {skimmed}</span>
          <span className="text-warning">changed since {changed}</span>
          <span>unviewed {counts.unviewed}</span>
        </p>
      )}
      {recovered ? (
        <Alert role="status" className="px-3 py-2 text-sm">
          <AlertDescription>The saved marks could not be read and were set aside. Progress starts again.</AlertDescription>
        </Alert>
      ) : null}
      {error ? (
        <Alert variant="destructive" role="alert" className="px-3 py-2 text-sm">
          <AlertDescription className="flex flex-wrap items-center gap-2 [overflow-wrap:anywhere]">
            {error}
            <Button type="button" variant="outline" size="xs" onClick={onRetry}>
              Retry
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}
    </div>
  );
}
