import { useMemo, useState } from 'react';
import { EmptyState } from '../../components/EmptyState';
import { ShowAllNodesSwitch } from '../../components/ShowAllNodesSwitch';
import { openEntityMenu } from '../../inspector';
import { ViewShell } from '../../components/view/ViewShell';
import type { ShowAllNodes } from '../../hooks/useShowAllNodes';
import { GraphCanvas } from './GraphCanvas';
import { GraphSidebar } from './GraphSidebar';
import { cellTitle, indexEdges, joinNodeImpact, layoutGraph, markNodes, type Graph } from './graphModel';
import { impactSummary, joinImpact, type Impact, type Matrix } from './model';
import { coverageNote } from './showAllModel';

interface ViewProps {
  graph: Graph;
  /** Gives the layer of each cell; the graph still draws without it, under one `unplaced` band. */
  matrix: Matrix | null;
  impact: Impact | null;
  /** The project's Show all nodes choice; the toolbar switch changes it and the page refetches. */
  showAll: ShowAllNodes;
}

/** A ready graph: packed cell boxes on a canvas, the impact overlay, and the cell list beside it. */
export function GraphView({ graph, matrix, impact, showAll }: ViewProps) {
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
  const summary = hovered
    ? `${hovered.name} · ${hovered.kind} · ${cellTitle(hovered.cell)} · ${hovered.file}:${hovered.line}`
    : `${graph.nodes.length.toLocaleString('en')} entities, ${model.edges.from.length.toLocaleString('en')} edges, ${model.layout.boxes.length} cells`;

  if (graph.nodes.length === 0) {
    return (
      <ViewShell className="structure-page">
        <EmptyState title="The graph is empty" detail="Structure placed no entity, so there is nothing to draw." />
      </ViewShell>
    );
  }
  return (
    <ViewShell
      className="structure-page"
      summary={impactSummary(impact)}
      toolbar={
        <>
          <ShowAllNodesSwitch checked={showAll.showAll} disabled={!showAll.ready || showAll.saving} error={showAll.error} onChange={showAll.setShowAll} />
          <p className="structure-note structure-summary" role="status">
            {summary}
            {coverageNote(graph)}
          </p>
        </>
      }
      settings={[
        { kind: 'toggle', id: 'edges', label: 'Edges', checked: showEdges, onChange: setShowEdges },
        {
          kind: 'toggle',
          id: 'impact-overlay',
          label: 'Impact overlay',
          checked: live,
          disabled: !hasMarks,
          reason: hasMarks ? undefined : 'Nothing changed to overlay',
          onChange: setOverlay,
        },
      ]}
    >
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
    </ViewShell>
  );
}
