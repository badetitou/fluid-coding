import { useCallback, useEffect, useMemo, useState, type MouseEvent } from 'react';
import {
  Background,
  Controls,
  MiniMap,
  ReactFlow,
  useNodesStore,
  type NodeChangeset,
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

// Stable references: v13 compares these identities on every render.
const nodeTypes = { trace: TraceNode, subagent: SubagentGroup };
const edgeTypes = { toolBatch: ToolBatchEdge };
const defaultEdgeOptions = { type: 'smoothstep' };

interface TraceCanvasProps {
  graph: SessionGraph;
  selectedId: string | null;
}

export function TraceCanvas({ graph, selectedId }: TraceCanvasProps) {
  const { onSelect } = useAnalysisActions();
  const mapped = useMemo(() => toFlowGraph(graph), [graph]);
  const [nodes, setNodes] = useState<TraceFlowNode[]>(mapped.nodes);
  const renderedCount = useNodesStore((state) => state.nodes.length);

  useEffect(() => {
    setNodes(mapped.nodes);
  }, [mapped.nodes]);

  const onNodesChange = useCallback((changes: NodeChangeset<TraceFlowNode>) => {
    setNodes((current) => changes.applyTo(current));
  }, []);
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
        onNodeClick={onNodeClick}
        onPaneClick={onPaneClick}
        fitView
        fitViewOptions={{ padding: 0.18 }}
        onlyRenderVisibleElements
        nodesConnectable={false}
        minZoom={0.2}
        maxZoom={2}
      >
        <Background color="var(--line)" gap={22} size={1} />
        <Controls showInteractive={false} />
        <MiniMap<TraceFlowNode>
          pannable
          zoomable
          nodeClassName={minimapClass}
          bgColor="var(--panel)"
          ariaLabel="Trace minimap"
        />
      </ReactFlow>
      <div className="trace-canvas-count" aria-live="polite">
        {renderedCount} nodes loaded
      </div>
    </div>
  );
}
