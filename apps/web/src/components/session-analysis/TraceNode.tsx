import { memo } from 'react';
import { Handle, Position, type NodeProps } from '@xyflow/react';
import { formatDuration, type TraceFlowNode } from '../../lib/sessionAnalysis';
import { useAnalysisActions } from './context';

function TraceNodeView({
  id,
  data,
  selected,
  sourcePosition,
  targetPosition,
}: NodeProps<TraceFlowNode>) {
  const { onToggleExpand, onSelect } = useAnalysisActions();
  const spanId = data.spanId;
  const tokens = data.tokens
    ? data.tokens.input + data.tokens.output + data.tokens.cacheRead
    : null;

  return (
    <div
      className="trace-node"
      data-fresh={data.fresh ?? undefined}
      data-kind={data.kind}
      data-expanded={data.expanded ? 'true' : undefined}
      data-selected={selected ? 'true' : undefined}
      data-error={data.errorType ? 'true' : undefined}
    >
      <Handle type="target" position={targetPosition ?? Position.Top} className="trace-handle" isConnectable={false} />
      <button type="button" className="trace-node-body" onClick={() => onSelect(id)}>
        <span className="trace-node-kind">{data.kind === 'mcpServer' ? 'MCP server' : data.kind}</span>
        <strong className="trace-node-label">{data.label}</strong>
        <span className="trace-node-meta">
          <span>{formatDuration(data.durationMs)}</span>
          {data.childCount > 0 ? <span>{data.childCount} spans</span> : null}
          {tokens !== null ? (
            <span className="trace-token-badge" title="input + output + cache read tokens">
              {tokens.toLocaleString()} tok
            </span>
          ) : null}
          {data.errorType ? <span className="trace-error-badge">{data.errorType}</span> : null}
        </span>
        {data.excerpt !== data.label ? (
          <p className="trace-excerpt">{data.excerpt}</p>
        ) : null}
      </button>
      {data.expandable && spanId ? (
        <button
          type="button"
          className="trace-expand"
          aria-label={`${data.expanded ? 'Collapse' : 'Expand'} ${data.label}`}
          onClick={(event) => {
            event.stopPropagation();
            onToggleExpand(spanId);
          }}
        >
          {data.expanded ? '−' : data.childCount > 0 ? `+${data.childCount}` : '+'}
        </button>
      ) : null}
      <Handle type="source" position={sourcePosition ?? Position.Bottom} className="trace-handle" isConnectable={false} />
    </div>
  );
}

/** memo keeps v13 from re-rendering every node when drag positions change. */
export const TraceNode = memo(TraceNodeView);
