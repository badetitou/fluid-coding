import { useNodesData } from '@xyflow/react';
import { EmptyState } from '../EmptyState';
import { formatDuration, type TraceFlowNode } from '../../lib/sessionAnalysis';
import { useAnalysisActions } from './context';

interface TraceInspectorProps {
  selectedId: string | null;
}

export function TraceInspector({ selectedId }: TraceInspectorProps) {
  const selected = useNodesData<TraceFlowNode>(selectedId ?? '');
  const { onToggleExpand } = useAnalysisActions();

  if (!selected) {
    return (
      <aside className="trace-inspector" aria-label="Span detail">
        <EmptyState
          title="No span selected"
          detail="Click a node to inspect its metadata. Message and tool content stays off by default."
        />
      </aside>
    );
  }

  const data = selected.data;
  const spanId = data.spanId;
  return (
    <aside className="trace-inspector" aria-label="Span detail">
      <div className="trace-inspector-head">
        <span className="trace-node-kind">{data.kind}</span>
        <strong>{data.label}</strong>
      </div>
      <dl className="trace-detail">
        <dt>duration</dt>
        <dd>{formatDuration(data.durationMs)}</dd>
        <dt>session</dt>
        <dd>{data.sessionId}</dd>
        <dt>span</dt>
        <dd>{spanId ?? '—'}</dd>
        <dt>depth</dt>
        <dd>{data.depth}</dd>
        <dt>nested spans</dt>
        <dd>{data.childCount}</dd>
        {data.errorType ? (
          <>
            <dt>error</dt>
            <dd className="trace-detail-error">{data.errorType}</dd>
          </>
        ) : null}
      </dl>
      {data.tokens ? (
        <div className="trace-tokens">
          <strong>Token usage</strong>
          <span>input {data.tokens.input.toLocaleString()}</span>
          <span>output {data.tokens.output.toLocaleString()}</span>
          <span>cache read {data.tokens.cacheRead.toLocaleString()}</span>
        </div>
      ) : null}
      <div className="trace-content">
        <strong>Content</strong>
        {data.contentRef ? (
          <code>{data.contentRef}</code>
        ) : (
          <p className="trace-content-off">
            Content not captured. Enable captureGenAiContent in Settings to record prompts and tool
            payloads on future runs.
          </p>
        )}
      </div>
      {data.expandable && spanId ? (
        <button type="button" className="btn btn-small" onClick={() => onToggleExpand(spanId)}>
          {data.expanded ? 'Collapse nested spans' : 'Expand nested spans'}
        </button>
      ) : null}
    </aside>
  );
}
