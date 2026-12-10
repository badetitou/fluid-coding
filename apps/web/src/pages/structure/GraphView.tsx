import { useMemo, useState } from 'react';
import { EmptyState } from '../../components/EmptyState';
import { openEntityMenu } from '../../inspector';
import { GraphCanvas } from './GraphCanvas';
import { GraphSidebar } from './GraphSidebar';
import { StructureHeader } from './StructureHeader';
import { cellTitle, indexEdges, joinNodeImpact, layoutGraph, markNodes, type Graph } from './graphModel';
import { impactSummary, joinImpact, type Impact, type Matrix } from './model';

interface ViewProps {
  graph: Graph;
  /** Gives the layer of each cell; the graph still draws without it, under one `unplaced` band. */
  matrix: Matrix | null;
  generation: string;
  rulesSource: 'file' | 'builtin' | undefined;
  impact: Impact | null;
}

/** A ready graph: packed cell boxes on a canvas, the impact overlay, and the cell list beside it. */
export function GraphView({ graph, matrix, generation, rulesSource, impact }: ViewProps) {
  const model = useMemo(
    () => ({ nodes: graph.nodes, layout: layoutGraph(graph.nodes, matrix), edges: indexEdges(graph.nodes, graph.edges) }),
    [graph, matrix],
  );
  const cellMarks = useMemo(() => joinImpact(impact), [impact]);
  const nodeMarks = useMemo(() => joinNodeImpact(impact), [impact]);
  const marked = useMemo(() => markNodes(graph.nodes, nodeMarks), [graph.nodes, nodeMarks]);
  const [selection, setSelection] = useState({ box: -1, node: -1 });
  const [fit, setFit] = useState({ box: -1, seq: 0 });
  const [hover, setHover] = useState(-1);
  const [overlay, setOverlay] = useState(true);
  const [showEdges, setShowEdges] = useState(true);
  const hasMarks = cellMarks.size > 0 || nodeMarks.size > 0;
  const live = overlay && hasMarks;

  const pickBox = (box: number) => {
    setSelection({ box, node: -1 });
    if (box >= 0) setFit((current) => ({ box, seq: current.seq + 1 }));
  };
  const pickNode = (node: number, move: boolean) => {
    const box = model.layout.boxOf[node] ?? -1;
    setSelection({ box, node });
    if (move && box >= 0) setFit((current) => ({ box, seq: current.seq + 1 }));
  };
  const hovered = model.nodes[hover];
  const truncated = graph.totalNodes > graph.nodes.length || graph.totalEdges > graph.edges.length;

  if (graph.nodes.length === 0) {
    return <EmptyState title="The graph is empty" detail="Structure placed no entity, so there is nothing to draw." />;
  }
  return (
    <div className="structure">
      <StructureHeader title="Structure graph" generation={generation} rulesSource={rulesSource} languages={matrix?.languages ?? []} impact={impactSummary(impact)} placed={graph.nodes.length} />
      <div className="structure-toolbar">
        <label className="structure-check"><input type="checkbox" checked={showEdges} onChange={() => setShowEdges((value) => !value)} />Edges</label>
        <label className="structure-check"><input type="checkbox" checked={live} disabled={!hasMarks} onChange={() => setOverlay((value) => !value)} />Impact overlay</label>
        <p className="structure-note structure-summary" role="status">
          {hovered ? `${hovered.name} · ${hovered.kind} · ${cellTitle(hovered.cell)} · ${hovered.file}:${hovered.line}` : `${graph.nodes.length.toLocaleString('en')} entities, ${model.edges.from.length.toLocaleString('en')} edges, ${model.layout.boxes.length} cells`}
          {truncated ? ` (capped: the server holds ${graph.totalNodes.toLocaleString('en')} entities and ${graph.totalEdges.toLocaleString('en')} edges)` : ''}
        </p>
      </div>
      <div className="graph-body">
        <GraphCanvas
          scene={{ layout: model.layout, edges: model.edges, nodeMarks: marked, cellMarks: live ? cellMarks : null, showEdges, selectedNode: selection.node, selectedBox: selection.box, hoverNode: -1 }}
          fit={fit}
          onPickNode={(node) => pickNode(node, false)}
          onPickBox={pickBox}
          onHover={setHover}
          onContextNode={(node, at) => {
            const key = model.nodes[node]?.key;
            if (key) openEntityMenu(key, at);
          }}
        />
        <GraphSidebar
          model={model}
          selection={selection}
          cellMarks={live ? cellMarks : null}
          nodeMark={live ? (nodeMarks.get(model.nodes[selection.node]?.key ?? '') ?? null) : null}
          onPickBox={pickBox}
          onPickNode={(node) => pickNode(node, true)}
        />
      </div>
      <p className="structure-note">Drag to pan, scroll to zoom. With the canvas focused: arrows pan, + and - zoom, 0 fits everything. The cell list is keyboard friendly: arrows move, Enter flies to the cell.</p>
    </div>
  );
}
