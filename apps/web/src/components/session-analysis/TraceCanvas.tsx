import { useCallback, useMemo, type MouseEvent } from 'react';
import {
  Background,
  Controls,
  MiniMap,
  ReactFlow,
  useNodesStore,
} from '@xyflow/react';
import type { SessionGraph } from '@fluid-coding/contracts';
import {
  toFlowGraph,
  type TraceFlowEdge,
  type TraceFlowNode,
} from '../../lib/sessionAnalysis';
import { useAnalysisActions } from './context';
import { SubagentGroup } from './SubagentGroup';
import { ToolBatchEdge } from './ToolBatchEdge';
import { TraceNode } from './TraceNode';
import { useLiveCanvas } from './useLiveCanvas';

// Stable references: v13 compares these identities on every render.
const nodeTypes = { trace: TraceNode, subagent: SubagentGroup };
const edgeTypes = { toolBatch: ToolBatchEdge };
const defaultEdgeOptions = { type: 'smoothstep' };

interface TraceCanvasProps {
  graph: SessionGraph;
  selectedId: string | null;
  live: boolean;
}

export function TraceCanvas({ graph, selectedId, live }: TraceCanvasProps) {
  const { onSelect } = useAnalysisActions();
  const mapped = useMemo(() => toFlowGraph(graph), [graph]);
  const renderedCount = useNodesStore((state) => state.nodes.length);
  const { nodes, onNodesChange, onNodeDragStop, follow, setFollow, stopFollow, onMoveStart, announcement } =
    useLiveCanvas(graph, mapped.nodes, live);
  const onNodeClick = useCallback(
    (_event: MouseEvent, node: TraceFlowNode) => onSelect(node.id),
    [onSelect],
  );
  const onPaneClick = useCallback(() => onSelect(''), [onSelect]);
  const minimapClass = useCallback(
    (node: TraceFlowNode) => `trace-minimap-${String(node.data.kind)}`,
    [],
  );
  const displayNodes = useMemo(
    () =>
      nodes.map((node) =>
        node.selected === (node.id === selectedId)
          ? node
          : { ...node, selected: node.id === selectedId },
      ),
    [nodes, selectedId],
  );

  return (
    <div className="trace-canvas">
      <ReactFlow<TraceFlowNode, TraceFlowEdge>
        nodes={displayNodes}
        edges={mapped.edges}
        nodeTypes={nodeTypes}
        edgeTypes={edgeTypes}
        defaultEdgeOptions={defaultEdgeOptions}
        onNodesChange={onNodesChange}
        onNodeDragStop={onNodeDragStop}
        onNodeClick={onNodeClick}
        onPaneClick={onPaneClick}
        onMoveStart={onMoveStart}
        fitView
        fitViewOptions={{ padding: 0.18 }}
        onlyRenderVisibleElements
        nodesConnectable={false}
        minZoom={0.2}
        maxZoom={2}
      >
        <Background color="var(--line)" gap={22} size={1} />
        <Controls
          showInteractive={false}
          onZoomIn={stopFollow}
          onZoomOut={stopFollow}
          onFitView={stopFollow}
        />
        <MiniMap<TraceFlowNode>
          pannable
          zoomable
          nodeClassName={minimapClass}
          bgColor="var(--panel)"
          ariaLabel="Trace minimap"
        />
      </ReactFlow>
      {live ? (
        <button
          type="button"
          className="trace-follow"
          aria-pressed={follow}
          onClick={() => setFollow(!follow)}
        >
          Follow
        </button>
      ) : null}
      <div className="trace-canvas-count">{renderedCount} nodes loaded</div>
      <div className="sr-only" aria-live="polite" role="status">
        {announcement}
      </div>
    </div>
  );
}
