import { useCallback, useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { ReactFlowProvider } from '@xyflow/react';
import '@xyflow/react/style.css';
import { EmptyState } from '../components/EmptyState';
import { Pill } from '../components/Pill';
import { ViewShell } from '../components/view/ViewShell';
import type { LayoutDirection } from '@fluid-coding/contracts';
import { AnalysisActionsProvider } from '../components/session-analysis/context';
import { ParentPicker } from '../components/session-analysis/ParentPicker';
import { LayoutToggle } from '../components/session-analysis/LayoutToggle';
import { TraceCanvas } from '../components/session-analysis/TraceCanvas';
import { TraceInspector } from '../components/session-analysis/TraceInspector';
import { useCaptureContent } from '../components/session-analysis/useCaptureContent';
import { useLiveAnalysis } from '../components/session-analysis/useLiveAnalysis';
import {
  analysisParams,
  focusNode,
  formatDuration,
  parseAnalysisQuery,
  setDirection,
  setParent,
  toggleExpand,
} from '../lib/sessionAnalysis';

/** Lazy route: the React Flow chunk and its CSS never enter the initial bundle. */
function SessionAnalysisPage() {
  const [params, setParams] = useSearchParams();
  const query = useMemo(() => parseAnalysisQuery(params), [params]);
  const idsKey = query.ids.join(',');
  const expandKey = query.expand.join(',');
  const { graph, error, loading, live } = useLiveAnalysis(
    idsKey,
    expandKey,
    query.direction,
    query.parent,
  );
  const captureContent = useCaptureContent();

  const onToggleExpand = useCallback(
    (spanId: string) => setParams(analysisParams(toggleExpand(query, spanId))),
    [query, setParams],
  );
  const onSelect = useCallback(
    (nodeId: string) => setParams(analysisParams(focusNode(query, nodeId || null))),
    [query, setParams],
  );
  const onDirection = useCallback(
    (direction: LayoutDirection) => setParams(analysisParams(setDirection(query, direction))),
    [query, setParams],
  );
  const onParent = useCallback(
    (parent: string) => setParams(analysisParams(setParent(query, parent))),
    [query, setParams],
  );
  const actions = useMemo(() => ({ onToggleExpand, onSelect }), [onToggleExpand, onSelect]);
  const [maximized, setMaximized] = useState(false);
  const toggleMaximized = useCallback(() => setMaximized((value) => !value), []);

  // Escape leaves the maximized view, like a dialog would.
  useEffect(() => {
    if (!maximized) return undefined;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setMaximized(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [maximized]);

  return (
    <ViewShell
      className={maximized ? 'analysis-page analysis-page--maximized' : 'analysis-page'}
      actions={
        <div className="header-pills">
          <ParentPicker value={query.parent} onChange={onParent} />
          <LayoutToggle direction={query.direction} onChange={onDirection} />
          {live ? (
            <Pill tone="good" dot>
              Live
            </Pill>
          ) : null}
          <Pill tone="accent">{graph?.stats.nodeCount ?? 0} nodes</Pill>
          <Pill tone="muted">{graph?.stats.toolCallCount ?? 0} calls</Pill>
          <Pill tone={graph && graph.stats.droppedNodes > 0 ? 'warn' : 'muted'}>
            {graph?.stats.droppedNodes ?? 0} dropped
          </Pill>
          <button
            type="button"
            className="btn btn-small"
            aria-pressed={maximized}
            onClick={toggleMaximized}
          >
            {maximized ? 'Restore' : 'Maximize'}
          </button>
        </div>
      }
    >

      {error ? (
        <p className="task-error" role="alert">
          {error}
        </p>
      ) : null}

      {!query.ids.length && !query.parent ? (
        <EmptyState
          title="No session selected"
          detail="Open a conversation from Agents or the agent dock to inspect its trace."
        />
      ) : loading ? (
        <div className="workspace-state" role="status">
          Loading trace…
        </div>
      ) : !graph ? null : graph.nodes.length === 0 ? (
        <EmptyState
          title="No spans captured"
          detail="This session has no telemetry yet. Tracing is on by default for local agent runs."
        />
      ) : (
        <div className="analysis-layout">
          <ReactFlowProvider>
            <AnalysisActionsProvider value={actions}>
              <div className="analysis-canvas-panel">
                <TraceCanvas
                  key={graph.direction}
                  graph={graph}
                  selectedId={query.selected}
                  live={live}
                />
              </div>
              <TraceInspector selectedId={query.selected} captureContent={captureContent} />
            </AnalysisActionsProvider>
          </ReactFlowProvider>
        </div>
      )}
      {graph ? (
        <p className="page-footnote">
          {graph.sessions.length} session{graph.sessions.length === 1 ? '' : 's'} ·{' '}
          {formatDuration(graph.stats.totalDurationMs)} recorded
        </p>
      ) : null}
    </ViewShell>
  );
}

export default SessionAnalysisPage;
