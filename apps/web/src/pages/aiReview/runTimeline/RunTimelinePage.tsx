import { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { EmptyState } from '../../../components/EmptyState';
import { Pill } from '../../../components/Pill';
import { ViewShell } from '../../../components/view/ViewShell';
import { useLiveAnalysis } from '../../../components/session-analysis/useLiveAnalysis';
import { parseAnalysisQuery } from '../../../lib/analysisQuery';
import { Skeleton } from '@/components/ui/skeleton';
import { TimelinePlot } from './TimelinePlot';
import { TimelineToolbar } from './TimelineToolbar';
import { buildTimeline, formatSpan, formatTokens, runTitle, type TimelineMode } from './model';

/** Run timeline: the agents of the selected sessions as bars on a shared time axis. */
export function RunTimelinePage() {
  const [params] = useSearchParams();
  const ids = useMemo(() => parseAnalysisQuery(params).ids, [params]);
  const { graph, error, loading, live } = useLiveAnalysis(ids.join(','), '');
  const [mode, setMode] = useState<TimelineMode>('time');
  const [search, setSearch] = useState('');
  const [zoomId, setZoomId] = useState<string | null>(null);
  const layout = useMemo(() => (graph ? buildTimeline(graph, { zoomId, query: search }) : null), [graph, zoomId, search]);

  // Escape leaves the zoom from anywhere on the page: a zoom moves the focus off the bar that was clicked.
  useEffect(() => {
    if (!zoomId) return undefined;
    const onKey = (event: KeyboardEvent) => {
      // The search box keeps its own Escape.
      if (event.key === 'Escape' && !(event.target instanceof HTMLInputElement)) setZoomId(null);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [zoomId]);

  const summary = graph && layout && !layout.noTiming && layout.bars.length > 0 ? (
    <>
      <strong className="text-foreground">{runTitle(graph)}</strong> · {formatSpan(layout.totalMs)} ·{' '}
      {formatTokens(layout.totalTokens)} tokens · cost unavailable
    </>
  ) : graph ? <strong className="text-foreground">{runTitle(graph)}</strong> : undefined;

  return (
    <ViewShell
      className="run-timeline-page"
      busy={loading}
      summary={summary}
      actions={live && layout && layout.bars.length > 0 ? <Pill tone="accent" dot>Live</Pill> : undefined}
      toolbar={
        layout && layout.bars.length > 0 ? (
          <TimelineToolbar
            mode={mode}
            onMode={setMode}
            query={search}
            onQuery={setSearch}
            zoomed={zoomId !== null}
            onResetZoom={() => setZoomId(null)}
          />
        ) : undefined
      }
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
      ) : !graph || !layout ? null : graph.nodes.length === 0 ? (
        <EmptyState title="No spans captured" detail="This session has no telemetry yet. Tracing is on by default for local agent runs." />
      ) : layout.noTiming ? (
        <EmptyState title="No timing recorded for this run" detail="It was rebuilt from the chat transcript, which keeps no start or end times. Session analysis shows its structure." />
      ) : (
        <div className="rounded-lg border bg-card">
          <TimelinePlot layout={layout} mode={mode} zoomId={zoomId} live={live} onZoom={(id) => setZoomId((held) => (held === id ? null : id))} />
        </div>
      )}
    </ViewShell>
  );
}

export default RunTimelinePage;
