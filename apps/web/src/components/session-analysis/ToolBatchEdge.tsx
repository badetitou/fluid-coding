import { memo } from 'react';
import {
  BaseEdge,
  EdgeLabelRenderer,
  getSmoothStepPath,
  type EdgeProps,
} from '@xyflow/react';
import {
  edgePaint,
  formatDuration,
  type TraceFlowEdge,
} from '../../lib/sessionAnalysis';
import { useAnalysisActions } from './context';

function ToolBatchEdgeView({
  id,
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  targetPosition,
  data,
  selected,
}: EdgeProps<TraceFlowEdge>) {
  const [path, labelX, labelY] = getSmoothStepPath({
    sourceX,
    sourceY,
    sourcePosition,
    targetX,
    targetY,
    targetPosition,
  });
  const paint = edgePaint(data?.intensity ?? 0, data?.errorCount ?? 0);
  const { onToggleExpand } = useAnalysisActions();
  const spanId = data?.expandSpanId;
  const toolNames = data?.toolNames ?? [];

  return (
    <>
      <BaseEdge
        id={id}
        path={path}
        interactionWidth={18}
        style={{
          stroke: paint.stroke,
          strokeWidth: selected ? paint.strokeWidth + 1 : paint.strokeWidth,
        }}
      />
      <EdgeLabelRenderer>
        <button
          type="button"
          className="trace-edge-label nodrag nopan"
          style={{ transform: `translate(-50%, -50%) translate(${labelX}px, ${labelY}px)` }}
          title={toolNames.length ? toolNames.join(', ') : 'Tool batch'}
          disabled={!spanId}
          onClick={() => {
            if (spanId) onToggleExpand(spanId);
          }}
        >
          <span>{data?.callCount ?? 0} calls</span>
          <span>{formatDuration(data?.avgDurationMs ?? 0)} avg</span>
        </button>
      </EdgeLabelRenderer>
    </>
  );
}

/** One arrow per consecutive tool batch; colour and width both encode call intensity. */
export const ToolBatchEdge = memo(ToolBatchEdgeView);
