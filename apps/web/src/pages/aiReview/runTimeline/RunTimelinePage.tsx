import { useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import { EmptyState } from '../../../components/EmptyState';
import { Pill } from '../../../components/Pill';
import { ViewShell } from '../../../components/view/ViewShell';
import { parseAnalysisQuery } from '../../../lib/analysisQuery';
import { Skeleton } from '@/components/ui/skeleton';
import { CatTimeline } from './CatTimeline';
import { useLiveTimeline } from './useLiveTimeline';

/** Run timeline: the selected sessions drawn by coding-agent-timeline's viewer. */
export function RunTimelinePage() {
  const [params] = useSearchParams();
  const ids = useMemo(() => parseAnalysisQuery(params).ids, [params]);
  const { dataset, unavailable, error, loading, live } = useLiveTimeline(ids.join(','));

  const empty =
    unavailable === 'no_spans' ? (
      <EmptyState title="No spans captured" detail="This session has no telemetry yet. Tracing is on by default for local agent runs." />
    ) : unavailable === 'no_timing' ? (
      <EmptyState title="No timing recorded for this run" detail="It was rebuilt from the chat transcript, which keeps no start or end times. Session analysis shows its structure." />
    ) : null;

  return (
    <ViewShell
      className="run-timeline-page"
      busy={loading}
      actions={live && dataset ? <Pill tone="accent" dot>Live</Pill> : undefined}
    >
      {error ? <p className="task-error" role="alert">{error}</p> : null}
      {ids.length === 0 ? (
        <EmptyState title="No session selected" detail="Open a conversation from Agents or the agent dock to see its timeline." />
      ) : loading ? (
        <div role="status" aria-label="Loading timeline" className="grid gap-2 rounded-lg border p-3">
          <Skeleton className="h-6 w-full" />
          <Skeleton className="h-6 w-3/4" />
          <Skeleton className="h-6 w-1/2" />
        </div>
      ) : empty ? (
        empty
      ) : dataset ? (
        <CatTimeline dataset={dataset} />
      ) : null}
    </ViewShell>
  );
}

export default RunTimelinePage;
