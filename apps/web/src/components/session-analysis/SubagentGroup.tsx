import { memo } from 'react';
import { Handle, Position, useNodeId, type NodeProps } from '@xyflow/react';
import { formatDuration, type TraceFlowNode } from '../../lib/sessionAnalysis';
import { useAnalysisActions } from './context';

function SubagentGroupView({
  data,
  selected,
  sourcePosition,
  targetPosition,
}: NodeProps<TraceFlowNode>) {
  const nodeId = useNodeId();
  const { onToggleExpand, onSelect } = useAnalysisActions();
  const spanId = data.spanId;

  return (
    <section
      className="trace-group"
      data-fresh={data.fresh ?? undefined}
      data-selected={selected ? 'true' : undefined}
      aria-label={`Subagent ${data.label} (${nodeId ?? 'unknown'})`}
    >
      <Handle type="target" position={targetPosition ?? Position.Top} className="trace-handle" isConnectable={false} />
      {data.breadcrumb.length ? (
        <nav className="trace-breadcrumb" aria-label="Subagent path">
          {data.breadcrumb.map((crumb, index) => (
            <span key={crumb.id}>
              {index > 0 ? <span aria-hidden="true"> › </span> : null}
              <button type="button" onClick={() => onSelect(crumb.id)}>
                {crumb.label}
              </button>
            </span>
          ))}
          <span aria-hidden="true"> › {data.label}</span>
        </nav>
      ) : null}
      <div className="trace-group-head">
        <span className="trace-node-kind">subagent · depth {data.depth}</span>
        <strong className="trace-node-label">{data.label}</strong>
        <span className="trace-node-meta">
          <span>{formatDuration(data.durationMs)}</span>
          <span>{data.childCount} nested spans</span>
          {data.errorType ? <span className="trace-error-badge">{data.errorType}</span> : null}
        </span>
      </div>
      {data.expandable && spanId ? (
        <button
          type="button"
          className="trace-group-toggle"
          aria-label={`${data.expanded ? 'Collapse' : 'Expand'} nested spans of ${data.label}`}
          onClick={(event) => {
            event.stopPropagation();
            onToggleExpand(spanId);
          }}
        >
          {data.expanded ? 'Collapse nested spans' : `Expand ${data.childCount} nested spans`}
        </button>
      ) : null}
      <Handle type="source" position={sourcePosition ?? Position.Bottom} className="trace-handle" isConnectable={false} />
    </section>
  );
}

/** Subagent nodes are React Flow parents; their children carry `parentId` from the mapping. */
export const SubagentGroup = memo(SubagentGroupView);
