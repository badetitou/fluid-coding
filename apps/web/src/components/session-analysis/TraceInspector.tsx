import { Button } from '@/components/ui/button';
import { useNodesData } from '@xyflow/react';
import { Link } from 'react-router-dom';
import { EmptyState } from '../EmptyState';
import { formatDuration, type TraceFlowNode } from '../../lib/sessionAnalysis';
import { useAnalysisActions } from './context';
import { contentNotice } from './contentNotice';

interface TraceInspectorProps {
  selectedId: string | null;
  /** The General setting `captureContent`, true when any level is on; `null` while it is loading. */
  captureContent: boolean | null;
}

function ContentMissing({ captureContent }: { captureContent: boolean | null }) {
  const notice = contentNotice(captureContent);
  if (notice.kind === 'off') {
    return (
      <p className="trace-content-off">
        Content capture is off, so prompts and tool payloads are not recorded. Turn on a{' '}
        <strong>Capture</strong> option in{' '}
        <Link to="/settings">Settings → General</Link> to record them on future runs.
      </p>
    );
  }
  if (notice.kind === 'empty') {
    return <p className="trace-content-off">This span recorded no prompt or tool content.</p>;
  }
  return <p className="trace-content-off">No prompt or tool content recorded for this span.</p>;
}

export function TraceInspector({ selectedId, captureContent }: TraceInspectorProps) {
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
          <ContentMissing captureContent={captureContent} />
        )}
      </div>
      {data.expandable && spanId ? (
        <Button type="button" variant="outline" size="xs" onClick={() => onToggleExpand(spanId)}>
          {data.expanded ? 'Collapse nested spans' : 'Expand nested spans'}
        </Button>
      ) : null}
    </aside>
  );
}
